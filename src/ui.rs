use crate::marker::{self, Tip};
use crate::{board::*, draw::*};
use ab_glyph::FontArc;
mod overlay;
use overlay::Overlay;
use std::{
    collections::BTreeSet,
    path::{Path, PathBuf},
    rc::Rc,
};
use tiny_skia::Pixmap;
pub const LEFT: i32 = 48;
pub const TOP: i32 = 44;
pub const FOOT: i32 = 66;
const TILE: i32 = 8;
#[derive(PartialEq, Clone, Copy, Debug)]
pub enum Action {
    New,
    Open,
    Save,
    SaveAs,
    Insert,
    Export,
    Undo,
    Redo,
    Less,
    More,
    Reset,
    Grid,
    Help,
    Quit,
    Write,
    Color(usize),
    Width(usize),
    Transparency(u8),
    Nib(Tip),
    Use(Tool),
    Palette,
    Accept,
    Cancel,
}
use Action::*;
struct Control(Area, Action, &'static str);
/// Tool, pen colour and width, marker colour, width and style.
type Choice = (Tool, (u32, usize), (u32, usize, marker::Style));
fn contains((x, y, w, h): Area, p: Pt) -> bool {
    p[0] >= x as f32 && p[0] < (x + w) as f32 && p[1] >= y as f32 && p[1] < (y + h) as f32
}
struct Dialog {
    action: Action,
    entry: String,
    at: Pt,
}
enum Drag {
    Sketch(Item),
    Pan(Pt),
    Move(usize, Pt, Item),
    /// The eraser is held down with `button`; `done` once it has removed something.
    Erase {
        button: u32,
        last: Pt,
        moved: bool,
        done: bool,
    },
}
pub struct App {
    pub board: Board,
    history: History,
    tool: Tool,
    color: u32,
    width: usize,
    grid: bool,
    marker: marker::Settings,
    mask: Option<marker::Mask>,
    dirty: bool,
    pub file: Option<PathBuf>,
    pub pix: Pixmap,
    pub font: FontArc,
    drag: Option<Drag>,
    selected: Option<usize>,
    dialog: Option<Dialog>,
    overlay: Option<Overlay>,
    /// The pixels an open dialog covers, to close it without drawing the board again.
    under: Option<(Area, Vec<u8>)>,
    /// What waits until the save dialog has saved.
    then: Option<Action>,
    /// The left button is down.
    held: bool,
    last_click: Option<(std::time::Instant, Pt)>,
    /// The swatches of the pen and the marker; a double click changes one.
    colors: [u32; 16],
    marks: [u32; 5],
    swatch_click: Option<(std::time::Instant, usize)>,
    /// Where changed swatches are kept; none in tests and previews.
    pub swatch_file: Option<PathBuf>,
    /// The board without the object being dragged, so a drag only draws that object.
    base: Option<Pixmap>,
    /// Screen areas of the dragged object as last drawn.
    moving: Vec<Area>,
    /// Small areas to send besides `damage`, such as the edges of a dragged shape.
    pub strips: Vec<Area>,
    /// The dragged object moved and is drawn again with the next frame.
    pub stale: bool,
    /// Only the status bar and the undo buttons need drawing again.
    pub status: bool,
    pub close: bool,
    pub tablet: bool,
    pub message: String,
    pub full: bool,
    pub damage: Option<Area>,
    remaining: usize,
}
impl App {
    pub fn new(w: u32, h: u32) -> Result<Self> {
        Ok(Self {
            board: Board::default(),
            history: History::default(),
            tool: Tool::Pen,
            color: COLORS[0],
            width: 1,
            grid: true,
            marker: Default::default(),
            mask: None,
            dirty: false,
            file: None,
            pix: Pixmap::new(w, h).ok_or("Ukuran layar")?,
            font: fonts()?,
            drag: None,
            selected: None,
            dialog: None,
            overlay: None,
            under: None,
            then: None,
            held: false,
            last_click: None,
            colors: COLORS,
            marks: marker::COLORS,
            swatch_click: None,
            swatch_file: None,
            base: None,
            moving: vec![],
            strips: vec![],
            stale: false,
            status: false,
            close: false,
            tablet: false,
            message: String::new(),
            full: true,
            damage: None,
            remaining: MAX_POINTS,
        })
    }
    pub fn title(&self) -> String {
        format!(
            "{}{} - Ruztpi Drawen",
            if self.dirty { "*" } else { "" },
            self.file
                .as_ref()
                .and_then(|p| p.file_name())
                .and_then(|p| p.to_str())
                .unwrap_or("Papan baru")
        )
    }
    fn size(&self) -> (i32, i32) {
        (self.pix.width() as i32, self.pix.height() as i32)
    }
    fn view(&self) -> View {
        let mut v = self.board.view.clone();
        v.origin = add(v.origin, [LEFT as f32, TOP as f32]);
        v
    }
    fn center(&self) -> Pt {
        let (w, h) = self.size();
        [(w + LEFT) as f32 / 2., (h + TOP - FOOT) as f32 / 2.]
    }
    fn controls(&self) -> Vec<Control> {
        let (w, h) = self.size();
        let mut out = vec![];
        let mut x = if w >= 914 { 146 } else { 6 };
        let simple = w < 780;
        for (a, label, len) in [
            (New, "Baru", 67),
            (Open, "Buka", 69),
            (Save, "Simpan", 84),
            (Insert, "Gambar", 86),
            (Export, "PNG", 63),
            (Undo, "Urung", 75),
            (Redo, "Ulang", 74),
        ] {
            let bw = if simple { 36 } else { len };
            out.push(Control((x, 6, bw, 32), a, if simple { "" } else { label }));
            x += bw + 3;
            if a == Save || a == Export {
                x += 5
            }
        }
        for (a, x, bw) in [
            (Less, w - 218, 32),
            (Reset, w - 184, 63),
            (More, w - 119, 32),
            (Grid, w - 78, 34),
            (Help, w - 41, 34),
        ] {
            out.push(Control((x, 6, bw, 32), a, ""))
        }
        let dy = ((h - TOP - FOOT - 6) / TOOLS.len() as i32).clamp(20, 42);
        for (i, (tool, _, _)) in TOOLS.iter().enumerate() {
            out.push(Control(
                (5, TOP + 4 + i as i32 * dy, 37, dy - 3),
                Use(*tool),
                "",
            ))
        }
        out.push(Control((8, h - 59, 35, 31), Palette, ""));
        let marker = self.tool == Tool::Marker;
        let step = if marker {
            if w < 640 {
                20
            } else {
                31
            }
        } else {
            ((w - 244) / 16).clamp(14, 31)
        };
        for i in 0..if marker { 5 } else { 16 } {
            out.push(Control(
                (53 + i * step, h - 56, step - 3, 25),
                Action::Color(i as usize),
                "",
            ))
        }
        if marker {
            let mut x = if w >= 790 { 315 } else { 62 + 5 * step };
            let gap = if w < 640 { 39 } else { 46 };
            for t in marker::TRANSPARENCIES {
                out.push(Control((x, h - 58, gap - 3, 29), Transparency(t), ""));
                x += gap;
            }
            x += if w < 640 { 4 } else { 12 };
            let gap = if w >= 790 { 65 } else { 33 };
            for tip in [Tip::Flat, Tip::Round] {
                out.push(Control((x, h - 58, gap - 3, 29), Nib(tip), ""));
                x += gap;
            }
        }
        for i in 0..5 {
            out.push(Control(
                (w - 185 + i * 36, h - 58, 33, 29),
                Width(i as usize),
                "",
            ))
        }
        out
    }
    fn popup(&self) -> Area {
        let (w, h) = self.size();
        let height = if self.dialog.as_ref().is_some_and(|d| d.action == Help) {
            294
        } else {
            144
        };
        let width = (w - 12).min(490);
        ((w - width) / 2, (h - height) / 2, width, height)
    }
    fn buttons(&self) -> [Control; 2] {
        let (x, y, w, h) = self.popup();
        [
            Control((x + w - 182, y + h - 40, 78, 28), Accept, "OK"),
            Control((x + w - 94, y + h - 40, 78, 28), Cancel, "Batal"),
        ]
    }
    pub fn render(&mut self) {
        let (w, h) = self.size();
        let v = self.view();
        let skip = if let Some(Drag::Move(i, _, _)) = &self.drag {
            Some(*i)
        } else {
            None
        };
        let layered = matches!(
            &self.drag,
            Some(Drag::Move(..))
                | Some(Drag::Sketch(Item {
                    mark: Mark::Segment(_)
                        | Mark::Pointer(_)
                        | Mark::Rectangle(_)
                        | Mark::Ellipse(_),
                    ..
                }))
        );
        let mut g = Draw {
            pix: &mut self.pix,
            font: &self.font,
        };
        g.board(&self.board, &v, self.grid, skip);
        self.base = layered.then(|| g.pix.clone());
        self.moving.clear();
        self.strips.clear();
        self.stale = false;
        // Whatever an open dialog covers is drawn anew.
        self.under = None;
        if let Some(Drag::Sketch(Item {
            mark: Mark::Highlight { points, style },
            at,
            color,
            size,
        })) = &self.drag
        {
            let mut mask = marker::Mask::new(g.pix, *color, *size * v.zoom, *style);
            mask.stroke(g.pix, v.screen(*at), v.zoom, points);
            self.mask = Some(mask)
        } else if let Some(Drag::Sketch(it) | Drag::Move(_, _, it)) = &self.drag {
            g.item(&v, it);
            if layered {
                self.moving = outline(&v, it);
            }
        }
        if let Some(i) = self.selected.filter(|_| skip.is_none()) {
            let (a, b) = self.board.objects[i].bounds();
            let [x, y] = v.screen(a);
            let [r, b] = v.screen(b);
            let pad = 5 + if matches!(self.board.objects[i].mark, Mark::Highlight { .. }) {
                (self.board.objects[i].size * v.zoom * 0.5).ceil() as i32
            } else {
                0
            };
            let (x, y, r, b) = (
                x as i32 - pad,
                y as i32 - pad,
                r as i32 + pad,
                b as i32 + pad,
            );
            g.frame((x, y, r - x, b - y), BLUE);
            for (x, y) in [(x, y), (r, y), (x, b), (r, b)] {
                g.rect((x - 2, y - 2, 5, 5), BLUE)
            }
        }
        self.render_chrome();
        self.full = false;
        self.status = false;
        self.damage = Some((0, 0, w, h));
    }
    /// The part of the window that shows the board, without the frame around it.
    fn canvas(&self) -> Area {
        let (w, h) = self.size();
        (LEFT, TOP, w - LEFT - 1, h - TOP - FOOT)
    }
    pub fn add_damage(&mut self, r: Area) {
        self.damage = Some(match self.damage {
            None => r,
            Some(old) => union(old, r),
        });
    }
    /// Draws on the canvas only: whatever `draw` paints of `r` outside it is put back.
    fn on_canvas(&mut self, r: Area, draw: impl FnOnce(&mut Self)) {
        let (w, h) = self.size();
        let window = intersect(r, (0, 0, w, h));
        let inside = intersect(window, self.canvas());
        let mut saved = vec![];
        if inside != window {
            let (x, y, rw, rh) = window;
            for row in y..y + rh {
                for col in x..x + rw {
                    if !contains(inside, [col as f32, row as f32]) {
                        let at = (row * w + col) as usize * 4;
                        let px: [u8; 4] = self.pix.data()[at..at + 4].try_into().unwrap();
                        saved.push((at, px));
                    }
                }
            }
        }
        draw(self);
        for (at, px) in saved {
            self.pix.data_mut()[at..at + 4].copy_from_slice(&px);
        }
        if inside.2 > 0 && inside.3 > 0 {
            self.add_damage(inside);
        }
    }
    /// Brings the picture up to date with the drag, once per frame.
    pub fn compose(&mut self) {
        if std::mem::take(&mut self.stale) && !self.full && !self.move_layer() {
            self.full = true;
        }
    }
    /// Draws a dragged shape or object again over the saved board. False without one.
    /// Only the pixels along its outline are restored and sent, not all it encloses.
    fn move_layer(&mut self) -> bool {
        let v = self.view();
        let item = match &self.drag {
            Some(Drag::Sketch(it) | Drag::Move(_, _, it)) => it.clone(),
            _ => return false,
        };
        let Some(base) = self.base.take() else {
            return false;
        };
        let (w, h) = self.size();
        let canvas = self.canvas();
        let old = std::mem::take(&mut self.moving);
        for &area in &old {
            let (x, y, aw, ah) = intersect(area, canvas);
            for row in y..y + ah {
                let at = (row * w + x) as usize * 4;
                self.pix.data_mut()[at..at + aw as usize * 4]
                    .copy_from_slice(&base.data()[at..at + aw as usize * 4]);
            }
        }
        let new = outline(&v, &item);
        // What the object paints on the frame around the canvas is put back.
        let mut frame = vec![];
        for &area in &new {
            let window = intersect(area, (0, 0, w, h));
            if intersect(window, canvas) == window {
                continue;
            }
            let (x, y, aw, ah) = window;
            for row in y..y + ah {
                for col in x..x + aw {
                    if !contains(canvas, [col as f32, row as f32]) {
                        let at = (row * w + col) as usize * 4;
                        let px: [u8; 4] = self.pix.data()[at..at + 4].try_into().unwrap();
                        frame.push((at, px));
                    }
                }
            }
        }
        Draw {
            pix: &mut self.pix,
            font: &self.font,
        }
        .item(&v, &item);
        for (at, px) in frame {
            self.pix.data_mut()[at..at + 4].copy_from_slice(&px);
        }
        for &area in old.iter().chain(&new) {
            let part = intersect(area, canvas);
            if part.2 > 0 && part.3 > 0 {
                self.strips.push(part);
            }
        }
        self.base = Some(base);
        self.moving = new;
        true
    }
    /// Removes what the held eraser passes over on its way to `p`.
    fn erase_to(&mut self, p: Pt) {
        let Some(Drag::Erase {
            button,
            last,
            moved,
            mut done,
        }) = self.drag.take()
        else {
            return;
        };
        let step = sub(p, last);
        let far = step[0].abs().max(step[1].abs());
        // A shaking pen tip must not erase what lies under the object just clicked.
        let moved = moved || far > 6.;
        if moved {
            let v = self.view();
            let (a, b) = (v.world(last), v.world(p));
            let samples = (far / 4.).ceil().max(1.) as usize;
            let points: Vec<Pt> = (0..=samples)
                .map(|i| add(a, scale(sub(b, a), i as f32 / samples as f32)))
                .collect();
            for i in self.board.touched(&points).into_iter().rev() {
                if !done {
                    self.mark();
                    done = true;
                }
                self.board.objects.remove(i);
                self.full = true;
            }
        }
        self.drag = Some(Drag::Erase {
            button,
            last: if moved { p } else { last },
            moved,
            done,
        });
    }
    /// After a pen stroke only the object count and the undo buttons differ.
    /// Returns the areas to send to the screen.
    pub fn render_status(&mut self) -> Vec<Area> {
        self.status = false;
        let mut areas = vec![];
        for Control(r, a, t) in self.controls() {
            if matches!(a, Undo | Redo) {
                let v = self.view();
                self.draw_control(r, a, t, &v);
                areas.push(r);
            }
        }
        self.redraw_status();
        areas.append(&mut self.strips);
        areas
    }
    fn draw_status(&mut self) {
        let (w, h) = self.size();
        let marker = self.tool == Tool::Marker;
        let width = if marker {
            self.marker.width
        } else {
            self.width
        };
        let (_, tool, key) = TOOLS.iter().find(|it| it.0 == self.tool).unwrap();
        let mut g = Draw {
            pix: &mut self.pix,
            font: &self.font,
        };
        let detail = if self.message.is_empty() && marker {
            if w < 640 {
                format!(
                    "Stabilo (M)  {} px  ·  {}%",
                    marker::WIDTHS[width],
                    self.marker.style.transparency
                )
            } else {
                format!(
                    "Stabilo (M)   {} px   ·   Transparansi {}%   ·   {} objek",
                    marker::WIDTHS[width],
                    self.marker.style.transparency,
                    self.board.objects.len()
                )
            }
        } else if self.message.is_empty() {
            format!(
                "{} ({})    ·    {} objek",
                tool,
                key.to_ascii_uppercase(),
                self.board.objects.len()
            )
        } else {
            self.message.clone()
        };
        g.bevel((3, h - 23, w - 300, 21), true);
        g.text(
            10,
            h - 20,
            &detail
                .chars()
                .take(((w - 318) / 8).max(10) as usize)
                .collect::<String>(),
            14.,
            INK,
        );
    }
    pub fn render_chrome(&mut self) {
        let (w, h) = self.size();
        let controls = self.controls();
        let popup = self.popup();
        let buttons = self.buttons();
        let v = self.view();
        let mut g = Draw {
            pix: &mut self.pix,
            font: &self.font,
        };
        g.rect((0, 0, w, TOP), FACE);
        g.rect((0, TOP, LEFT, h - TOP), FACE);
        g.rect((0, h - FOOT, w, FOOT), FACE);
        g.bevel((LEFT - 2, TOP - 2, w - LEFT + 2, h - TOP - FOOT + 4), true);
        if w >= 914 {
            g.rect((5, 6, 133, 32), NAVY);
            g.line([15., 29.], [24., 15.], 3., 0xffcd55);
            g.line([22., 28.], [31., 18.], 2., WHITE);
            g.text(35, 14, "Ruztpi Drawen", 15., WHITE);
        }
        self.draw_swatch_labels();
        for Control(area, a, t) in controls {
            self.draw_control(area, a, t, &v);
        }
        self.draw_status();
        let mut g = Draw {
            pix: &mut self.pix,
            font: &self.font,
        };
        g.bevel((w - 294, h - 23, 168, 21), true);
        g.dot(
            [(w - 282) as f32, (h - 13) as f32],
            4.,
            if self.tablet { 0x16834e } else { 0x79818b },
        );
        g.text(
            w - 272,
            h - 20,
            if self.tablet {
                "Sensor pena terdeteksi"
            } else {
                "Tekanan tetap"
            },
            14.,
            INK,
        );
        g.bevel((w - 123, h - 23, 120, 21), true);
        g.text(w - 114, h - 20, "F1   Bantuan", 14., INK);
        if let Some(d) = &self.dialog {
            let (x, y, bw, bh) = popup;
            g.rect((x + 4, y + 4, bw, bh), 0x697481);
            g.button(popup, false);
            g.rect((x + 3, y + 3, bw - 6, 26), NAVY);
            let title = if d.action == Help {
                "Ruztpi Drawen   •   Bantuan"
            } else {
                "Tambahkan teks"
            };
            g.text(x + 12, y + 7, title, 17., WHITE);
            if d.action == Help {
                for (i, s) in [
                    "V   Pilih dan pindahkan       P   Pena       E   Hapus objek",
                    "M   Stabilo    1–5   Ketebalan    B   Ember    C   Warna",
                    "L   Garis      A   Panah      R   Kotak      O   Elips      T   Teks",
                    "H / tombol tengah   Geser papan     Roda   Perbesar",
                    "Delete   Hapus pilihan      Esc   Batal      G   Kisi titik",
                    "Ctrl+Z / Y   Urung / Ulang        Ctrl+N / O   Baru / Buka",
                    "Ctrl+S   Simpan     Ctrl+Shift+S   Simpan sebagai",
                    "Ctrl+I   Sisipkan PNG     Ctrl+E   Ekspor area yang terlihat",
                    "Gunakan pena XInput 2 untuk mengatur tebal goresan.",
                ]
                .iter()
                .enumerate()
                {
                    g.text(x + 16, y + 40 + i as i32 * 23, s, 15., INK);
                }
            } else {
                g.text(
                    x + 16,
                    y + 37,
                    "Teks satu baris • Enter untuk menaruh di papan",
                    15.,
                    INK,
                );
                g.rect((x + 16, y + 61, bw - 32, 29), WHITE);
                g.bevel((x + 16, y + 61, bw - 32, 29), true);
                let end = g.text(x + 22, y + 67, &tail(&d.entry, 46), 16., INK);
                g.rect((end + 1, y + 66, 1, 18), INK);
            }
            for Control(r, _, t) in buttons {
                g.button(r, false);
                g.text(r.0 + 21, r.1 + 6, t, 16., INK);
            }
        }
        self.draw_overlay();
    }
    /// The current colour and the marker's captions beside the swatches.
    fn draw_swatch_labels(&mut self) {
        let (w, h) = self.size();
        let marker = self.tool == Tool::Marker;
        let color = if marker {
            self.marker.color
        } else {
            self.color
        };
        let mut g = Draw {
            pix: &mut self.pix,
            font: &self.font,
        };
        if marker && w >= 790 {
            g.text(219, h - 51, "Transparansi", 15., INK);
        }
        if marker && w >= 890 {
            g.text(w - 264, h - 51, "Tebal (px)", 15., INK);
        }
        g.rect((8, h - 59, 35, 31), color);
        g.bevel((8, h - 59, 35, 31), true);
    }
    /// What the toolbars show of the current tool.
    fn choice(&self) -> Choice {
        (
            self.tool,
            (self.color, self.width),
            (self.marker.color, self.marker.width, self.marker.style),
        )
    }
    /// Redraws the parts of the toolbars that differ from `before`. The board is not touched.
    fn retool(&mut self, before: Choice, swatches: bool) {
        let (w, h) = self.size();
        let v = self.view();
        if before.0 != self.tool {
            for Control(r, a, t) in self.controls() {
                if a == Use(before.0) || a == Use(self.tool) {
                    self.draw_control(r, a, t, &v);
                    self.strips.push(r);
                }
            }
        }
        let marker_changed = (before.0 == Tool::Marker) != (self.tool == Tool::Marker);
        let now = self.choice();
        if swatches || marker_changed || before.1 != now.1 || before.2 != now.2 {
            let strip = (0, h - 62, w, 38);
            Draw {
                pix: &mut self.pix,
                font: &self.font,
            }
            .rect(strip, FACE);
            self.draw_swatch_labels();
            for Control(r, a, t) in self.controls() {
                if r.1 >= strip.1 {
                    self.draw_control(r, a, t, &v);
                }
            }
            self.strips.push(strip);
        }
        self.redraw_status();
    }
    fn redraw_status(&mut self) {
        let (w, h) = self.size();
        let bar = (3, h - 23, w - 300, 21);
        Draw {
            pix: &mut self.pix,
            font: &self.font,
        }
        .rect(bar, FACE);
        self.draw_status();
        self.strips.push(bar);
    }
    fn draw_control(&mut self, area: Area, a: Action, t: &str, v: &View) {
        if a == Palette {
            return;
        }
        let (x, y, bw, bh) = area;
        let marker = self.tool == Tool::Marker;
        let (color, width, palette) = if marker {
            (self.marker.color, self.marker.width, &self.marks[..])
        } else {
            (self.color, self.width, &self.colors[..])
        };
        let mut g = Draw {
            pix: &mut self.pix,
            font: &self.font,
        };
        let cx = x + bw / 2;
        let cy = y + bh / 2;
        let on = a == Use(self.tool)
            || a == Grid && self.grid
            || a == Width(width)
            || a == Transparency(self.marker.style.transparency)
            || a == Nib(self.marker.style.tip);
        g.button(area, on);
        match a {
            Action::Color(i) => {
                g.rect(area, palette[i]);
                g.bevel(area, true);
                if palette[i] == color {
                    g.frame((x - 2, y - 2, bw + 4, bh + 4), INK);
                    g.frame((x + 1, y + 1, bw - 2, bh - 2), WHITE)
                }
            }
            Transparency(t) => {
                g.text(cx - 13, cy - 7, &format!("{t}%"), 14., INK);
            }
            Nib(tip) => {
                let nx = if bw > 40 { x + 12 } else { cx };
                if tip == Tip::Flat {
                    g.rect((nx - 5, cy - 5, 10, 10), INK)
                } else {
                    g.dot([nx as f32, cy as f32], 5., INK)
                }
                if bw > 40 {
                    g.text(
                        x + 22,
                        cy - 7,
                        if tip == Tip::Flat { "Datar" } else { "Bulat" },
                        14.,
                        INK,
                    );
                }
            }
            Width(i) if marker => {
                let n = marker::WIDTHS[i] as u8;
                g.text(
                    cx - if i == 0 { 4 } else { 8 },
                    cy - 8,
                    &n.to_string(),
                    15.,
                    INK,
                );
            }
            Width(i) => g.dot([cx as f32, cy as f32], (WIDTHS[i] / 2.).max(1.), INK),
            Reset => {
                let s = format!("{:.0}%", v.zoom * 100.);
                g.text(cx - 4 * s.len() as i32, cy - 8, &s, 15., INK);
            }
            _ => {
                let disabled = (a == Undo || a == Redo) && !self.history.available(a == Redo);
                icon(
                    &mut g,
                    a,
                    if t.is_empty() { cx } else { x + 16 },
                    cy,
                    disabled,
                );
                if !t.is_empty() {
                    g.text(
                        x + 30,
                        cy - 8,
                        t,
                        15.,
                        if disabled { 0x777777 } else { INK },
                    );
                }
            }
        }
    }
    pub fn export(&self, path: &Path) -> Result<()> {
        let (w, h) = self.size();
        let mut pix =
            Pixmap::new((w - LEFT) as u32, (h - TOP - FOOT) as u32).ok_or("Layar terlalu kecil")?;
        Draw {
            pix: &mut pix,
            font: &self.font,
        }
        .board(&self.board, &self.board.view, false, None);
        atomic(path, &pix.encode_png()?)
    }
    fn mark(&mut self) {
        self.history.record(&self.board);
        self.dirty = true;
        self.selected = None
    }
    fn append(&mut self, it: Item) {
        if self.board.objects.len() >= MAX_ITEMS {
            self.message = "Batas 3.000 objek".into();
            return;
        }
        self.mark();
        self.board.objects.push(Rc::new(it))
    }
    fn remove(&mut self, i: usize) {
        self.mark();
        self.board.objects.remove(i);
    }
    fn new_board(&mut self, board: Board, path: Option<PathBuf>) {
        self.board = board;
        self.file = path;
        self.history = History::default();
        self.dirty = false;
        self.selected = None;
    }
    pub fn open(&mut self, path: PathBuf) -> Result<()> {
        self.new_board(Board::load(&path)?, Some(path));
        Ok(())
    }
    pub fn action(&mut self, a: Action) {
        // Choosing a tool or colour, or opening a dialog, leaves the board as it is.
        let clean = !self.full && self.dialog.is_none() && self.drag.is_none();
        let choosing = matches!(
            a,
            Use(_) | Action::Color(_) | Width(_) | Transparency(_) | Nib(_)
        );
        let opening = matches!(a, Palette | Open | Insert | Export | SaveAs)
            || a == Save && self.file.is_none()
            || self.dirty && matches!(a, New | Open | Quit);
        if clean && (opening || choosing && self.selected.is_none()) {
            let before = self.choice();
            let message = !std::mem::take(&mut self.message).is_empty();
            self.mask = None;
            if choosing {
                self.execute(a);
                self.retool(before, false);
                return;
            }
            if self.dirty && matches!(a, New | Open | Quit) {
                self.ask_save(a);
            } else {
                self.execute(a);
            }
            if message {
                self.redraw_status();
            }
            self.show_overlay();
            return;
        }
        self.full = true;
        self.message.clear();
        self.mask = None;
        self.base = None;
        if a == Cancel {
            self.close_overlay();
            self.dialog = None;
            self.drag = None;
            self.selected = None;
            return;
        }
        if a == Accept {
            if let Err(e) = self.accept() {
                self.message = format!("Gagal: {e}")
            }
            return;
        }
        self.drag = None;
        if self.dirty && matches!(a, New | Open | Quit) {
            self.ask_save(a);
            return;
        }
        self.execute(a)
    }
    fn execute(&mut self, a: Action) {
        let pos = self.center();
        let center = self.view().world(pos);
        match a {
            Quit => self.close = true,
            New => self.new_board(Board::default(), None),
            Use(t) => {
                self.tool = t;
                self.selected = None
            }
            Action::Color(i) if self.tool == Tool::Marker => self.marker.color = self.marks[i],
            Width(i) if self.tool == Tool::Marker => self.marker.width = i,
            Transparency(t) => self.marker.style.transparency = t,
            Nib(tip) => self.marker.style.tip = tip,
            Action::Color(i) => self.color = self.colors[i],
            Width(i) => self.width = i,
            Undo | Redo => {
                if self.history.step(&mut self.board, a == Redo) {
                    self.dirty = true;
                    self.selected = None
                }
            }
            Less | More | Reset => self.zoom(
                pos,
                match a {
                    Less => 0.8,
                    More => 1.25,
                    _ => 1. / self.board.view.zoom,
                },
            ),
            Grid => self.grid = !self.grid,
            Save if self.file.is_some() => {
                self.save_current();
            }
            Save | SaveAs => self.open_files(SaveAs),
            Open | Insert | Export => self.open_files(a),
            Palette => self.open_palette(),
            Help => {
                self.dialog = Some(Dialog {
                    action: a,
                    entry: String::new(),
                    at: center,
                })
            }
            _ => (),
        }
    }
    fn save_current(&mut self) -> bool {
        let Some(path) = &self.file else { return false };
        match self.board.save(path) {
            Ok(()) => {
                self.dirty = false;
                self.message = "Papan disimpan".into();
                true
            }
            Err(e) => {
                self.message = format!("Gagal: {e}");
                false
            }
        }
    }
    fn accept(&mut self) -> Result<()> {
        let Some(d) = self.dialog.take() else {
            return Ok(());
        };
        if d.action == Write && !d.entry.trim().is_empty() {
            self.append(Item {
                at: d.at,
                color: self.color,
                size: [16., 21., 28., 38., 54.][self.width],
                mark: Mark::Label(d.entry),
            })
        }
        Ok(())
    }
    /// Bucket: fills the area of one colour around `p`, as far as the canvas shows it.
    /// With `shown`, the window already holds the board and nothing is drawn twice.
    fn fill(&mut self, p: Pt, shown: bool) {
        if shown {
            self.full = false;
            self.status = true;
        }
        let left = MAX_POINTS - self.board.used().0;
        let v = self.view();
        let drawn = (!shown).then(|| {
            let mut layer = self.pix.clone();
            Draw {
                pix: &mut layer,
                font: &self.font,
            }
            .board(&self.board, &v, false, None);
            layer
        });
        let layer = drawn.as_ref().unwrap_or(&self.pix);
        let (w, h) = self.size();
        let visible = (LEFT, TOP, w - LEFT, h - TOP - FOOT);
        let seed = (p[0] as i32, p[1] as i32);
        let through = (shown && self.grid).then_some(GRID);
        let runs = crate::fill::region(layer, visible, seed, through);
        let Some(x0) = runs.iter().map(|r| r[0]).min() else {
            return;
        };
        let y0 = runs[0][1];
        if runs.len() > left {
            self.message = "Area terlalu rumit untuk diisi".into();
            return;
        }
        let at = (seed.1 as u32 * layer.width() + seed.0 as u32) as usize * 4;
        let c = self.color;
        let clicked = &layer.data()[at..at + 3];
        if clicked == [(c >> 16) as u8, (c >> 8) as u8, c as u8]
            || self.board.objects.len() >= MAX_ITEMS
        {
            return;
        }
        let item = Item {
            at: v.world([x0 as f32, y0 as f32]),
            color: c,
            size: 1. / v.zoom,
            mark: Mark::Area(
                runs.iter()
                    .map(|&[x, y, n]| [(x - x0) as u16, (y - y0) as u16, n as u16])
                    .collect(),
            ),
        };
        if shown {
            // The new area lies on top of everything, so it is simply painted over the window.
            let right = runs.iter().map(|r| r[0] + r[2]).max().unwrap_or(x0);
            let bottom = runs.last().map_or(y0, |r| r[1]) + 1;
            let bounds = (x0 - 1, y0 - 1, right - x0 + 2, bottom - y0 + 2);
            self.on_canvas(bounds, |app| {
                Draw {
                    pix: &mut app.pix,
                    font: &app.font,
                }
                .item(&v, &item)
            });
        }
        self.append(item);
    }
    fn zoom(&mut self, pos: Pt, k: f32) {
        self.board.view.zoom_at(
            sub(pos, [LEFT as f32, TOP as f32]),
            self.board.view.zoom * k,
        );
        self.full = true
    }
    pub fn press(&mut self, p: Pt, button: u32, pressure: f32) {
        if button == 1 {
            self.held = true;
        }
        if self.overlay.is_some() {
            self.overlay_press(p, button);
            return;
        }
        if self.dialog.is_some() {
            for Control(r, a, _) in self.buttons() {
                if contains(r, p) {
                    self.action(a);
                    break;
                }
            }
            return;
        }
        if self.drag.is_some() {
            return;
        }
        if button == 1 {
            for Control(r, a, _) in self.controls() {
                if contains(r, p) {
                    self.action(a);
                    if let Action::Color(i) = a {
                        self.swatch_clicked(i);
                    }
                    return;
                }
            }
        }
        let (w, h) = self.size();
        if !contains((LEFT, TOP, w - LEFT, h - TOP - FOOT), p) {
            return;
        }
        if button == 4 || button == 5 {
            self.zoom(p, if button == 4 { 1.25 } else { 0.8 });
            return;
        }
        let quick = !self.full && self.selected.is_none();
        self.message.clear();
        self.full = true;
        self.selected = None;
        let at = self.view().world(p);
        if button == 2 || self.tool == Tool::Pan {
            self.drag = Some(Drag::Pan(sub(p, self.board.view.origin)));
            return;
        }
        if button == 3 || self.tool == Tool::Erase {
            let mut done = false;
            if let Some(i) = self.board.hit(at) {
                self.remove(i);
                done = true;
            }
            self.full = !quick || done;
            self.status = true;
            self.drag = Some(Drag::Erase {
                button,
                last: p,
                moved: false,
                done,
            });
            return;
        }
        if button != 1 {
            return;
        }
        let mark = match self.tool {
            Tool::Pick => {
                self.selected = self.board.hit(at);
                if let Some(i) = self.selected {
                    let item = (*self.board.objects[i]).clone();
                    self.drag = Some(Drag::Move(i, sub(at, item.at), item))
                }
                return;
            }
            Tool::Text => {
                self.dialog = Some(Dialog {
                    action: Write,
                    entry: String::new(),
                    at,
                });
                return;
            }
            Tool::Fill => {
                self.fill(p, quick);
                return;
            }
            Tool::Pen | Tool::Marker => {
                self.remaining = MAX_POINTS - self.board.used().0;
                if self.remaining == 0 {
                    self.message = "Batas titik tercapai".into();
                    return;
                }
                let points = vec![[0., 0., pressure]];
                if self.tool == Tool::Marker {
                    Mark::Highlight {
                        points,
                        style: self.marker.style,
                    }
                } else {
                    Mark::Ink(points)
                }
            }
            Tool::Line => Mark::Segment([0.; 2]),
            Tool::Arrow => Mark::Pointer([0.; 2]),
            Tool::Box => Mark::Rectangle([0.; 2]),
            Tool::Oval => Mark::Ellipse([0.; 2]),
            _ => return,
        };
        if quick && matches!(mark, Mark::Ink(_)) {
            let radius =
                crate::draw::pressure(WIDTHS[self.width] * self.board.view.zoom, pressure) * 0.5;
            let pad = radius.ceil() as i32 + 2;
            let dot = (
                p[0] as i32 - pad,
                p[1] as i32 - pad,
                pad * 2 + 1,
                pad * 2 + 1,
            );
            let color = self.color;
            self.on_canvas(dot, |app| {
                Draw {
                    pix: &mut app.pix,
                    font: &app.font,
                }
                .dot(p, radius, color)
            });
            self.full = false;
        }
        // A shape starts on the picture already on screen: nothing to draw again.
        if quick
            && matches!(
                mark,
                Mark::Segment(_) | Mark::Pointer(_) | Mark::Rectangle(_) | Mark::Ellipse(_)
            )
        {
            self.base = Some(self.pix.clone());
            self.moving.clear();
            self.full = false;
        }
        let (color, size) = if self.tool == Tool::Marker {
            let size = marker::WIDTHS[self.marker.width];
            if quick {
                let width = size * self.board.view.zoom;
                let mut mask =
                    marker::Mask::new(&self.pix, self.marker.color, width, self.marker.style);
                let pos = self.view().screen(at);
                self.on_canvas(around(pos, pos, width), |app| {
                    mask.segment(&mut app.pix, pos, pos, pressure, pressure);
                });
                self.full = false;
                self.mask = Some(mask);
            }
            (self.marker.color, size)
        } else {
            (self.color, WIDTHS[self.width])
        };
        self.drag = Some(Drag::Sketch(Item {
            at,
            color,
            size,
            mark,
        }));
    }
    pub fn motion(&mut self, p: Pt, level: f32) {
        if self.overlay.is_some() {
            self.overlay_motion(p);
            return;
        }
        if matches!(self.drag, Some(Drag::Erase { .. })) {
            self.erase_to(p);
            return;
        }
        let v = self.view();
        let q = v.world(p);
        match &mut self.drag {
            None | Some(Drag::Erase { .. }) => return,
            Some(Drag::Pan(delta)) => self.board.view.origin = sub(p, *delta),
            Some(Drag::Move(_, delta, it)) => it.at = sub(q, *delta),
            Some(Drag::Sketch(it)) => {
                let d = sub(q, it.at);
                match &mut it.mark {
                    Mark::Ink(points) | Mark::Highlight { points, .. } => {
                        let [x, y, prev] = *points.last().unwrap();
                        let a = add(v.screen(it.at), scale([x, y], v.zoom));
                        if (a[0] - p[0]).abs() + (a[1] - p[1]).abs() < 0.65
                            || points.len() >= self.remaining
                        {
                            return;
                        }
                        points.push([d[0], d[1], level]);
                        // Between pen samples only transmit the dirty strip; keep all samples.
                        if !self.full {
                            let (color, size) = (it.color, it.size * v.zoom);
                            let b = add(v.screen(it.at), scale(d, v.zoom));
                            let mask = self.mask.take();
                            let area = match mask {
                                Some(_) => around(a, b, size),
                                None => around(a, p, size),
                            };
                            let mut mask = mask;
                            self.on_canvas(area, |app| match &mut mask {
                                Some(mask) => {
                                    mask.segment(&mut app.pix, a, b, prev, level);
                                }
                                None => {
                                    Draw {
                                        pix: &mut app.pix,
                                        font: &app.font,
                                    }
                                    .segment(
                                        a,
                                        p,
                                        pressure(size, (prev + level) * 0.5),
                                        color,
                                    );
                                }
                            });
                            self.mask = mask;
                            return;
                        }
                    }
                    Mark::Segment(b) | Mark::Pointer(b) | Mark::Ellipse(b) | Mark::Rectangle(b) => {
                        *b = d
                    }
                    _ => (),
                }
            }
        }
        // Many samples arrive per frame; the object is only drawn for the frame.
        if !self.full && self.base.is_some() {
            self.stale = true;
            return;
        }
        self.full = true;
    }
    pub fn release(&mut self, p: Pt, button: u32) {
        let erasing = match self.drag {
            Some(Drag::Erase { button, .. }) => Some(button),
            _ => None,
        };
        if button != 1 && button != 2 && erasing != Some(button) {
            return;
        }
        if button == 1 {
            self.held = false;
        }
        if self.overlay.is_some() {
            if button == 1 {
                self.overlay_release(p);
            }
            return;
        }
        if let Some(held) = erasing {
            if held == button {
                self.erase_to(p);
                self.drag = None;
            }
            return;
        }
        if !matches!(
            self.drag,
            Some(Drag::Sketch(Item {
                mark: Mark::Ink(_) | Mark::Highlight { .. },
                ..
            }))
        ) {
            self.motion(p, 1.)
        }
        self.mask = None;
        self.compose();
        // A dragged shape is already on screen as it will stay.
        let layered = self.base.take().is_some();
        match self.drag.take() {
            Some(Drag::Sketch(it)) => {
                let drawn = layered || matches!(it.mark, Mark::Ink(_) | Mark::Highlight { .. });
                if drawn && !self.full && self.board.objects.len() < MAX_ITEMS {
                    self.append(it);
                    self.status = true;
                    return;
                }
                self.append(it)
            }
            Some(Drag::Move(i, _, it)) => {
                if self.board.objects[i].at != it.at {
                    self.mark();
                    self.board.objects[i] = Rc::new(it)
                }
                self.selected = Some(i)
            }
            Some(Drag::Pan(_)) => (),
            Some(Drag::Erase { .. }) | None => return,
        }
        self.full = true;
    }
    pub fn key(&mut self, sym: u32, ctrl: bool, shift: bool) {
        if self.overlay.is_some() {
            self.overlay_key(sym, ctrl, shift);
            return;
        }
        if sym == 0xff1b {
            self.action(Cancel);
            return;
        }
        if let Some(d) = &mut self.dialog {
            self.full = true;
            if sym == 0xff0d || sym == 0xff8d {
                self.action(Accept);
                return;
            }
            if d.action == Help {
                return;
            }
            if sym == 0xff08 {
                d.entry.pop();
            } else if ctrl && matches!(sym, 97 | 117) {
                d.entry.clear()
            } else if !ctrl && d.entry.len() < 508 {
                if let Some(c) = char::from_u32(sym) {
                    if (32..=126).contains(&sym) || (160..=255).contains(&sym) {
                        d.entry.push(c)
                    }
                }
            }
            return;
        }
        if self.drag.is_some() {
            return;
        }
        if sym == 0xffbe {
            self.action(Help);
            return;
        }
        if sym == 0xffff {
            if let Some(i) = self.selected {
                self.remove(i);
                self.full = true
            }
            return;
        }
        let ch = char::from_u32(sym).unwrap_or(' ').to_ascii_lowercase();
        if ctrl {
            let a = match ch {
                'z' if shift => Redo,
                'z' => Undo,
                'y' => Redo,
                's' if shift => SaveAs,
                's' => Save,
                'n' => New,
                'o' => Open,
                'i' => Insert,
                'e' => Export,
                'q' => Quit,
                _ => return,
            };
            self.action(a)
        } else if let Some((tool, _, _)) = TOOLS.iter().find(|e| e.2 == ch) {
            self.action(Use(*tool))
        } else {
            match ch {
                'g' => self.action(Grid),
                'c' => self.action(Palette),
                '-' => self.action(Less),
                '=' | '+' => self.action(More),
                '0' => self.action(Reset),
                '1'..='5' => self.action(Width(ch as usize - '1' as usize)),
                _ => (),
            }
        }
    }
}
fn union((x, y, w, h): Area, (a, b, c, d): Area) -> Area {
    let (left, top) = (x.min(a), y.min(b));
    (
        left,
        top,
        (x + w).max(a + c) - left,
        (y + h).max(b + d) - top,
    )
}
fn intersect((x, y, w, h): Area, (a, b, c, d): Area) -> Area {
    let (left, top) = (x.max(a), y.max(b));
    (
        left,
        top,
        ((x + w).min(a + c) - left).max(0),
        ((y + h).min(b + d) - top).max(0),
    )
}
/// Everything a stroke of `width` from `a` to `b` can touch.
fn around(a: Pt, b: Pt, width: f32) -> Area {
    let margin = (width / 2.).ceil() as i32 + 2;
    (
        a[0].min(b[0]).floor() as i32 - margin,
        a[1].min(b[1]).floor() as i32 - margin,
        (a[0] - b[0]).abs().ceil() as i32 + 2 * margin + 1,
        (a[1] - b[1]).abs().ceil() as i32 + 2 * margin + 1,
    )
}
/// Everything an object can touch on screen, arrow heads included.
fn screen_area(v: &View, it: &Item) -> Area {
    let (lo, hi) = it.bounds();
    around(v.screen(lo), v.screen(hi), it.size * v.zoom * 9. + 20.)
}
/// Small screen areas that together hold every pixel an object paints. Shapes are
/// followed along their edges, so a large one does not cost its whole inside.
fn outline(v: &View, it: &Item) -> Vec<Area> {
    let width = it.size * v.zoom;
    let at = v.screen(it.at);
    let end = |d: Pt| add(at, scale(d, v.zoom));
    // Half the line, plus room for round caps and the soft edge.
    let margin = width * 0.75 + 2.;
    let mut tiles = BTreeSet::new();
    let dot = |tiles: &mut BTreeSet<(i32, i32)>, p: Pt, m: f32| {
        let cell = |v: f32| (v / TILE as f32).floor() as i32;
        // Far outside any window; this also bounds the work at high zoom.
        let near = |v: f32| v.clamp(-64., 2112.);
        for row in cell(near(p[1] - m))..=cell(near(p[1] + m)) {
            for col in cell(near(p[0] - m))..=cell(near(p[0] + m)) {
                tiles.insert((row, col));
            }
        }
    };
    let along = |tiles: &mut BTreeSet<(i32, i32)>, a: Pt, b: Pt| {
        let d = sub(b, a);
        let n = (d[0].abs().max(d[1].abs()) / 4.).ceil().clamp(1., 4096.) as usize;
        for i in 0..=n {
            dot(tiles, add(a, scale(d, i as f32 / n as f32)), margin);
        }
    };
    match it.mark {
        Mark::Segment(d) => along(&mut tiles, at, end(d)),
        Mark::Pointer(d) => {
            along(&mut tiles, at, end(d));
            dot(&mut tiles, end(d), (width * 3.8).max(9.) * 1.2 + margin);
        }
        Mark::Rectangle(d) => {
            let (a, c) = (at, end(d));
            let (b, e) = ([c[0], a[1]], [a[0], c[1]]);
            for (from, to) in [(a, b), (b, c), (c, e), (e, a)] {
                along(&mut tiles, from, to);
            }
        }
        Mark::Ellipse(d) => {
            let centre = end(scale(d, 0.5));
            let radius = scale(d, 0.5 * v.zoom);
            let n = 128;
            let point = |i: usize| {
                let t = i as f32 / n as f32 * std::f32::consts::TAU;
                add(centre, [radius[0] * t.cos(), radius[1] * t.sin()])
            };
            for i in 0..n {
                along(&mut tiles, point(i), point(i + 1));
            }
        }
        _ => return vec![screen_area(v, it)],
    }
    // Neighbouring tiles in a row, then equal rows below each other, become one area.
    let mut rows: Vec<Area> = vec![];
    for (row, col) in tiles {
        let (x, y) = (col * TILE, row * TILE);
        match rows.last_mut() {
            Some(r) if r.1 == y && r.0 + r.2 == x => r.2 += TILE,
            _ => rows.push((x, y, TILE, TILE)),
        }
    }
    let mut out: Vec<Area> = vec![];
    for r in rows {
        match out
            .iter_mut()
            .find(|o| o.0 == r.0 && o.2 == r.2 && o.1 + o.3 == r.1)
        {
            Some(o) => o.3 += r.3,
            None => out.push(r),
        }
    }
    out
}
fn tail(s: &str, n: usize) -> String {
    s.chars()
        .skip(s.chars().count().saturating_sub(n))
        .collect()
}

fn icon(g: &mut Draw, a: Action, x: i32, y: i32, disabled: bool) {
    let c = if disabled { 0x989895 } else { INK };
    let p = |dx: i32, dy: i32| [(x + dx) as f32, (y + dy) as f32];
    let r = |dx, dy, w, h| (x + dx, y + dy, w, h);
    match a {
        New => {
            g.rect(r(-7, -9, 14, 18), WHITE);
            g.frame(r(-7, -9, 14, 18), c);
            for i in 0..3 {
                g.rect(r(-4, -4 + 4 * i, 8, 1), BLUE)
            }
        }
        Open => {
            g.rect(r(-10, -6, 8, 5), 0xd49022);
            g.rect(r(-10, -4, 20, 12), 0xf9ce61);
            g.frame(r(-10, -4, 20, 12), c);
            g.rect(r(-9, -2, 18, 2), WHITE)
        }
        Save => {
            g.rect(r(-9, -9, 18, 18), BLUE);
            g.frame(r(-9, -9, 18, 18), c);
            g.rect(r(-5, -8, 10, 6), WHITE);
            g.rect(r(1, -8, 3, 5), c);
            g.rect(r(-6, 1, 12, 7), WHITE);
            g.rect(r(-4, 3, 8, 1), BLUE);
            g.rect(r(-4, 5, 8, 1), BLUE)
        }
        Export => {
            g.frame(r(-9, 3, 18, 6), c);
            g.rect(r(-8, 2, 16, 3), FACE);
            g.arrow(p(0, -9), p(0, 4), 2.4, BLUE)
        }
        Insert => {
            g.rect(r(-10, -8, 20, 16), WHITE);
            g.frame(r(-10, -8, 20, 16), c);
            g.dot(p(4, -4), 2.4, 0xf3ac29);
            g.line(p(-8, 5), p(-3, -2), 3., 0x128267);
            g.line(p(-3, -2), p(5, 5), 3., 0x128267)
        }
        Undo | Redo => {
            let k = if a == Undo { 1 } else { -1 };
            g.line(p(7 * k, 6), p(7 * k, -3), 2.3, c);
            g.arrow(p(7 * k, -3), p(-8 * k, -3), 2.3, c)
        }
        Less | More => {
            g.rect(r(-7, -1, 15, 3), c);
            if a == More {
                g.rect(r(-1, -7, 3, 15), c)
            }
        }
        Grid => {
            for i in -1..=1 {
                for j in -1..=1 {
                    g.rect(r(i * 6 - 1, j * 6 - 1, 3, 3), BLUE)
                }
            }
        }
        Help => {
            g.dot(p(0, 0), 10., BLUE);
            g.text(x - 5, y - 10, "?", 20., WHITE);
        }
        Use(tool) => match tool {
            Tool::Pick => {
                for j in 0..15 {
                    g.rect(r(-6, -9 + j, 1 + j * 3 / 4, 1), c)
                }
                g.line(p(-2, 1), p(3, 9), 3., c)
            }
            Tool::Pen => {
                g.line(p(-7, 7), p(7, -7), 6., c);
                g.line(p(-5, 5), p(6, -6), 4., 0xf7ba35);
                g.line(p(5, -5), p(7, -7), 4., 0xe45f4d);
                g.line(p(-8, 8), p(-10, 10), 1.5, c)
            }
            Tool::Marker => {
                g.rect(r(-11, 7, 21, 4), 0xffde23);
                g.line(p(-4, 4), p(6, -6), 10., c);
                g.line(p(-4, 4), p(6, -6), 7., 0xffef33);
                g.line(p(-1, 0), p(2, 3), 2., c);
                g.rect(r(-9, 4, 6, 4), c);
            }
            Tool::Erase => {
                g.line(p(-5, 4), p(5, -5), 11., c);
                g.line(p(-5, 4), p(5, -5), 8., 0xf58288);
                g.line(p(-5, 4), p(-3, 2), 8., WHITE);
                g.rect(r(-7, 9, 17, 1), c)
            }
            Tool::Fill => {
                g.line(p(-8, -1), p(0, -9), 2., c);
                g.line(p(0, -9), p(7, -2), 2., c);
                g.line(p(7, -2), p(-1, 6), 2., c);
                g.line(p(-1, 6), p(-8, -1), 2., c);
                g.line(p(-5, -1), p(5, -2), 2., BLUE);
                g.line(p(-4, 1), p(2, 1), 4., BLUE);
                g.dot(p(8, 6), 2.6, BLUE)
            }
            Tool::Line => g.line(p(-8, 8), p(8, -8), 2.4, c),
            Tool::Arrow => g.arrow(p(-8, 8), p(8, -8), 2.4, BLUE),
            Tool::Box => {
                g.frame(r(-10, -7, 21, 15), BLUE);
                g.frame(r(-9, -6, 19, 13), BLUE)
            }
            Tool::Oval => g.item(
                &View::default(),
                &Item {
                    at: p(-10, -7),
                    color: BLUE,
                    size: 2.,
                    mark: Mark::Ellipse([20., 14.]),
                },
            ),
            Tool::Text => {
                g.rect(r(-8, -9, 17, 3), c);
                g.rect(r(-1, -9, 3, 18), c);
                g.rect(r(-4, 7, 9, 2), c)
            }
            Tool::Pan => {
                for (dx, dy) in [(0, 10), (10, 0), (-10, 0), (0, -10)] {
                    g.arrow(p(0, 0), p(dx, dy), 1.7, c)
                }
            }
        },
        _ => (),
    }
}
