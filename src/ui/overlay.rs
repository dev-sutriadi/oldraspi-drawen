//! The dialogs shared by Ruztpi applications (open, save, save changes, colour palette),
//! shown inside the Drawen window.
use super::*;
use ruztpi_dialog::{
    highlight_colors, standard_colors, Answer, ColorDialog, ColorOutcome, ColorPalette, FileDialog,
    FileIcon, MessageBox, Outcome, Pick, COLOR_HEIGHT, COLOR_WIDTH, HEIGHT, WIDTH,
};
use std::time::{Duration, Instant};

const TITLE: i32 = 26;
const DOUBLE_CLICK: Duration = Duration::from_millis(500);

pub(super) enum Overlay {
    File(Box<FileDialog>, Action),
    /// "Save changes?" before the action.
    Ask(Box<MessageBox>, Action),
    Palette(Box<ColorPalette>),
    /// The colour of the tool, or of the swatch with this number.
    Color(Box<ColorDialog>, Option<usize>),
}

/// What an event told the dialog.
enum Told {
    Stay,
    Close,
    Path(PathBuf, Action),
    Answer(Answer, Action),
    Color(u32),
    MoreColors,
}

fn picked(pick: Pick) -> Told {
    match pick {
        Pick::Color(c) => Told::Color(c),
        Pick::More => Told::MoreColors,
        Pick::Cancel | Pick::NoColor => Told::Close,
        Pick::Stay => Told::Stay,
    }
}

fn mixed(color: ColorOutcome) -> Told {
    match color {
        ColorOutcome::Accept(c) => Told::Color(c),
        ColorOutcome::Cancel => Told::Close,
        ColorOutcome::Stay => Told::Stay,
    }
}

fn filed(outcome: Outcome, action: Action) -> Told {
    match outcome {
        Outcome::Accept(path) => Told::Path(path, action),
        Outcome::Cancel => Told::Close,
        Outcome::Stay => Told::Stay,
    }
}

impl App {
    pub(super) fn open_files(&mut self, action: Action) {
        let dir = self
            .file
            .as_ref()
            .and_then(|p| p.parent())
            .filter(|p| !p.as_os_str().is_empty())
            .map(Path::to_path_buf)
            .or_else(|| std::env::var_os("HOME").map(PathBuf::from))
            .unwrap_or_else(|| ".".into());
        let stem = self
            .file
            .as_ref()
            .and_then(|p| p.file_stem())
            .map_or("papan".into(), |n| n.to_string_lossy().into_owned());
        let dialog = match action {
            Open => FileDialog::open(&dir)
                .extensions(&["rdrawen"])
                .type_label("Papan Drawen"),
            SaveAs => FileDialog::save(&dir, &format!("{stem}.rdrawen"))
                .extensions(&["rdrawen"])
                .type_label("Papan Drawen")
                .current(self.file.as_deref()),
            Export => FileDialog::save(&dir, &format!("{stem}.png"))
                .extensions(&["png"])
                .type_label("PNG")
                .icon(FileIcon::Picture),
            _ => FileDialog::open(&dir)
                .extensions(&["png"])
                .type_label("PNG")
                .icon(FileIcon::Picture),
        };
        self.overlay = Some(Overlay::File(Box::new(dialog), action));
    }

    pub(super) fn ask_save(&mut self, action: Action) {
        let name = self
            .file
            .as_ref()
            .and_then(|p| p.file_name())
            .map_or("Papan baru".into(), |n| n.to_string_lossy().into_owned());
        self.overlay = Some(Overlay::Ask(
            Box::new(MessageBox::save_changes(&name)),
            action,
        ));
    }

    pub(super) fn open_palette(&mut self) {
        let marker = self.tool == Tool::Marker;
        let palette = if marker {
            ColorPalette::new(&highlight_colors(), 5, Some(self.marker.color))
        } else {
            ColorPalette::new(&standard_colors(), 8, Some(self.color))
        };
        self.overlay = Some(Overlay::Palette(Box::new(palette.with_more())));
    }

    /// The second click on a swatch opens the colour dialog to change it.
    pub(super) fn swatch_clicked(&mut self, i: usize) {
        let now = Instant::now();
        // The marker has its own swatches, numbered after the pen's.
        let slot = if self.tool == Tool::Marker {
            self.colors.len() + i
        } else {
            i
        };
        let double = self
            .swatch_click
            .is_some_and(|(t, s)| s == slot && now - t < DOUBLE_CLICK);
        self.swatch_click = (!double).then_some((now, slot));
        if double {
            let color = if self.tool == Tool::Marker {
                self.marks[i]
            } else {
                self.colors[i]
            };
            self.overlay = Some(Overlay::Color(Box::new(ColorDialog::new(color)), Some(i)));
            self.show_overlay();
        }
    }

    fn set_swatch(&mut self, i: usize, color: u32) {
        if self.tool == Tool::Marker {
            self.marks[i] = color
        } else {
            self.colors[i] = color
        }
        if let Err(e) = self.save_swatches() {
            self.message = format!("Palet tidak tersimpan: {e}")
        }
    }

    fn save_swatches(&self) -> Result<()> {
        let Some(path) = &self.swatch_file else {
            return Ok(());
        };
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let data = serde_json::to_vec(&(&self.colors, &self.marks))?;
        crate::board::atomic(path, &data)
    }

    /// Keeps changed swatches in `path` and takes over what an earlier run left there.
    pub fn use_swatches(&mut self, path: PathBuf) {
        let saved = std::fs::read(&path)
            .ok()
            .and_then(|d| serde_json::from_slice::<([u32; 16], [u32; 5])>(&d).ok());
        if let Some((colors, marks)) = saved {
            self.colors = colors.map(|c| c & 0xffffff);
            self.marks = marks.map(|c| c & 0xffffff);
            self.color = self.colors[0];
            self.marker.color = self.marks[0];
        }
        self.swatch_file = Some(path);
    }

    /// Where the dialog's own pixels go, and its title if it has a title bar.
    pub(super) fn overlay_area(&self) -> Option<(Area, Option<&str>)> {
        let (w, h) = self.size();
        let ((cw, ch), title) = match self.overlay.as_ref()? {
            Overlay::Palette(p) => {
                let (cw, ch) = p.size();
                return Some(((6, (h - FOOT - ch).max(0), cw, ch), None));
            }
            Overlay::File(d, _) => ((WIDTH, HEIGHT), d.title()),
            Overlay::Ask(m, _) => (m.size(), m.title()),
            Overlay::Color(d, _) => ((COLOR_WIDTH, COLOR_HEIGHT), d.title()),
        };
        Some((
            ((w - cw) / 2, (h - ch - TITLE) / 2 + TITLE, cw, ch),
            Some(title),
        ))
    }

    /// Draws the dialog over the window and returns the area it covers.
    pub(super) fn draw_overlay(&mut self) -> Option<Area> {
        let (area, title) = self.overlay_area()?;
        let title = title.map(str::to_string);
        let (x, y, w, h) = area;
        let outer = match &title {
            Some(_) => (x - 3, y - TITLE - 3, w + 6, h + TITLE + 6),
            None => (x - 2, y - 2, w + 4, h + 4),
        };
        self.keep_under(outer);
        let mut g = Draw {
            pix: &mut self.pix,
            font: &self.font,
        };
        g.button(outer, false);
        if let Some(title) = title {
            g.rect((x, y - TITLE, w, TITLE - 2), NAVY);
            g.text(x + 8, y - TITLE + 3, &title, 16., WHITE);
        }
        let src: &[u32] = match self.overlay.as_mut()? {
            Overlay::File(d, _) => d.render(),
            Overlay::Ask(m, _) => m.render(),
            Overlay::Palette(p) => p.render(),
            Overlay::Color(d, _) => d.render(),
        };
        let (pw, ph) = (self.pix.width() as i32, self.pix.height() as i32);
        let data = self.pix.data_mut();
        for j in 0..h {
            for i in 0..w {
                let (px, py) = (x + i, y + j);
                if px >= 0 && py >= 0 && px < pw && py < ph {
                    let c = src[(j * w + i) as usize];
                    let at = (py * pw + px) as usize * 4;
                    data[at..at + 4].copy_from_slice(&[
                        (c >> 16) as u8,
                        (c >> 8) as u8,
                        c as u8,
                        255,
                    ]);
                }
            }
        }
        Some(outer)
    }

    /// Saves what the dialog will cover; a dialog of another size first gives back its own.
    fn keep_under(&mut self, area: Area) {
        let (w, h) = self.size();
        let area = intersect(area, (0, 0, w, h));
        if self.under.as_ref().is_some_and(|u| u.0 == area) {
            return;
        }
        self.uncover();
        let (x, y, aw, ah) = area;
        let mut saved = Vec::with_capacity((aw * ah * 4) as usize);
        for row in y..y + ah {
            let at = (row * w + x) as usize * 4;
            saved.extend_from_slice(&self.pix.data()[at..at + aw as usize * 4]);
        }
        self.under = Some((area, saved));
    }

    fn uncover(&mut self) {
        let Some(((x, y, aw, ah), saved)) = self.under.take() else {
            return;
        };
        let (w, _) = self.size();
        for (line, row) in saved.chunks_exact(aw.max(1) as usize * 4).zip(y..y + ah) {
            let at = (row * w + x) as usize * 4;
            self.pix.data_mut()[at..at + line.len()].copy_from_slice(line);
        }
        self.add_damage((x, y, aw, ah));
    }

    /// Draws a dialog that was just opened, unless the whole window is drawn anyway.
    pub(super) fn show_overlay(&mut self) {
        if !self.full {
            if let Some(area) = self.draw_overlay() {
                self.add_damage(area);
            }
        }
    }

    /// Repaints only the dialog after an event that changed nothing else.
    fn refresh_overlay(&mut self) {
        if !self.full {
            if let Some(area) = self.draw_overlay() {
                self.add_damage(area);
            }
        }
    }

    pub(super) fn overlay_key(&mut self, sym: u32, ctrl: bool, shift: bool) {
        let told = match self.overlay.as_mut() {
            Some(Overlay::File(d, a)) => filed(d.key_with(sym, ctrl, shift), *a),
            Some(Overlay::Ask(m, a)) => m.key(sym).map_or(Told::Stay, |n| Told::Answer(n, *a)),
            Some(Overlay::Palette(p)) => picked(p.key(sym)),
            Some(Overlay::Color(d, _)) => mixed(d.key(sym)),
            None => return,
        };
        self.told(told);
    }

    pub(super) fn overlay_press(&mut self, p: Pt, button: u32) {
        let Some(((x, y, w, h), _)) = self.overlay_area() else {
            return;
        };
        let at = (p[0] as i32 - x, p[1] as i32 - y);
        if button == 4 || button == 5 {
            if let Some(Overlay::File(d, _)) = self.overlay.as_mut() {
                d.wheel(button == 5);
                self.refresh_overlay();
            }
            return;
        }
        if button != 1 {
            return;
        }
        let now = Instant::now();
        let double = self.last_click.is_some_and(|(t, q)| {
            now - t < DOUBLE_CLICK && (q[0] - p[0]).abs() + (q[1] - p[1]).abs() < 8.
        });
        self.last_click = (!double).then_some((now, p));
        let outside = at.0 < 0 || at.1 < 0 || at.0 >= w || at.1 >= h;
        let told = match self.overlay.as_mut() {
            Some(Overlay::File(d, a)) => filed(d.press(at.0, at.1, double), *a),
            Some(Overlay::Ask(m, _)) => {
                m.press(at.0, at.1);
                Told::Stay
            }
            // A click beside the palette puts it away.
            Some(Overlay::Palette(_)) if outside => Told::Close,
            Some(Overlay::Color(d, _)) => {
                d.press(at.0, at.1);
                Told::Stay
            }
            _ => Told::Stay,
        };
        self.told(told);
    }

    pub(super) fn overlay_motion(&mut self, p: Pt) {
        let Some(((x, y, _, _), _)) = self.overlay_area() else {
            return;
        };
        let at = (p[0] as i32 - x, p[1] as i32 - y);
        // Plain hovering only matters to the palette, which names the colour under the pointer.
        let changed = match self.overlay.as_mut() {
            Some(Overlay::Palette(c)) => c.motion(at.0, at.1),
            Some(Overlay::File(d, _)) if self.held => {
                d.motion(at.0, at.1);
                true
            }
            Some(Overlay::Color(d, _)) if self.held => {
                d.motion(at.0, at.1);
                true
            }
            _ => false,
        };
        if changed {
            self.refresh_overlay();
        }
    }

    pub(super) fn overlay_release(&mut self, p: Pt) {
        let Some(((x, y, _, _), _)) = self.overlay_area() else {
            return;
        };
        let at = (p[0] as i32 - x, p[1] as i32 - y);
        let told = match self.overlay.as_mut() {
            Some(Overlay::File(d, a)) => filed(d.release(at.0, at.1), *a),
            Some(Overlay::Ask(m, a)) => m
                .release(at.0, at.1)
                .map_or(Told::Stay, |n| Told::Answer(n, *a)),
            Some(Overlay::Palette(c)) => picked(c.release(at.0, at.1)),
            Some(Overlay::Color(d, _)) => mixed(d.release(at.0, at.1)),
            None => return,
        };
        self.told(told);
    }

    pub(super) fn close_overlay(&mut self) {
        if !self.full {
            self.uncover();
        }
        self.overlay = None;
        self.then = None;
    }

    fn told(&mut self, told: Told) {
        match told {
            Told::Stay => self.refresh_overlay(),
            Told::Close => self.close_overlay(),
            Told::Color(c) => {
                let before = self.choice();
                let swatch = match self.overlay {
                    Some(Overlay::Color(_, slot)) => slot,
                    _ => None,
                };
                if let Some(i) = swatch {
                    self.set_swatch(i, c);
                }
                if self.tool == Tool::Marker {
                    self.marker.color = c
                } else {
                    self.color = c
                }
                self.close_overlay();
                if !self.full {
                    self.retool(before, swatch.is_some());
                }
            }
            Told::MoreColors => {
                let current = if self.tool == Tool::Marker {
                    self.marker.color
                } else {
                    self.color
                };
                self.overlay = Some(Overlay::Color(Box::new(ColorDialog::new(current)), None));
                self.show_overlay()
            }
            Told::Answer(Answer::Cancel, _) => self.close_overlay(),
            Told::Answer(answer, action) => {
                self.overlay = None;
                self.full = true;
                match answer {
                    Answer::Yes if self.file.is_some() => {
                        if self.save_current() {
                            self.execute(action)
                        }
                    }
                    Answer::Yes => {
                        self.open_files(SaveAs);
                        self.then = Some(action)
                    }
                    Answer::No => self.execute(action),
                    _ => (),
                }
            }
            Told::Path(path, action) => {
                self.overlay = None;
                self.full = true;
                match self.chosen(path, action) {
                    Ok(()) => {
                        if let Some(next) = self.then.take() {
                            self.execute(next)
                        }
                    }
                    Err(e) => {
                        self.then = None;
                        self.message = format!("Gagal: {e}")
                    }
                }
            }
        }
    }

    /// The file dialog returned a path. It has already asked before replacing a file.
    fn chosen(&mut self, path: PathBuf, action: Action) -> Result<()> {
        match action {
            SaveAs => {
                self.board.save(&path)?;
                self.file = Some(path);
                self.dirty = false;
                self.message = "Papan disimpan".into()
            }
            Open => self.open(path)?,
            Export => {
                self.export(&path)?;
                self.message = "PNG disimpan".into()
            }
            Insert => {
                let pos = self.center();
                let at = sub(self.view().world(pos), [100., 80.]);
                let img = self.board.image(&path, at, 400. / self.board.view.zoom)?;
                self.append(img);
                self.tool = Tool::Pick;
            }
            _ => (),
        }
        Ok(())
    }
}
