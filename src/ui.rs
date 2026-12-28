use crate::marker::{self, Tip};
use crate::{board::*, draw::*};
use ab_glyph::FontArc;
use std::{
    path::{Path, PathBuf},
    rc::Rc,
};
use tiny_skia::Pixmap;
pub const LEFT: i32 = 48;
pub const TOP: i32 = 44;
pub const FOOT: i32 = 66;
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
    Accept,
    Cancel,
}
use Action::*;
struct Control(Area, Action, &'static str);
fn contains((x, y, w, h): Area, p: Pt) -> bool {
    p[0] >= x as f32 && p[0] < (x + w) as f32 && p[1] >= y as f32 && p[1] < (y + h) as f32
}
struct Dialog {
    action: Action,
    entry: String,
    at: Pt,
    confirm: bool,
}
enum Drag {
    Sketch(Item),
    Pan(Pt),
    Move(usize, Pt, Item),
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
    pub close: bool,
    pub tablet: bool,
    pub message: String,
    pub full: bool,
    pub chrome: bool,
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
            close: false,
            tablet: false,
            message: String::new(),
            full: true,
            chrome: false,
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
        let dy = ((h - TOP - FOOT - 6) / TOOLS.len() as i32).clamp(22, 42);
        for (i, (tool, _, _)) in TOOLS.iter().enumerate() {
            out.push(Control(
                (5, TOP + 4 + i as i32 * dy, 37, dy - 3),
                Use(*tool),
                "",
            ))
        }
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

        let mut g = Draw {
            pix: &mut self.pix,
            font: &self.font,
        };
        let skip = if let Some(Drag::Move(i, _, _)) = &self.drag {
            Some(*i)
        } else {
            None
        };
        g.board(&self.board, &v, self.grid, skip);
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
            g.item(&v, it)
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
        self.chrome = false;
        self.damage = Some((0, 0, w, h));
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
        let marker = self.tool == Tool::Marker;
        let (color, width, palette) = if marker {
            (self.marker.color, self.marker.width, &marker::COLORS[..])
        } else {
            (self.color, self.width, &COLORS[..])
        };
        if marker && w >= 790 {
            g.text(219, h - 51, "Transparansi", 15., INK);
        }
        if marker && w >= 890 {
            g.text(w - 264, h - 51, "Tebal (px)", 15., INK);
        }
        g.rect((8, h - 59, 35, 31), color);
        g.bevel((8, h - 59, 35, 31), true);
        for Control(area @ (x, y, bw, bh), a, t) in controls {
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
        let (_, tool, key) = TOOLS.iter().find(|it| it.0 == self.tool).unwrap();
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
            let title = if d.confirm {
                "Konfirmasi"
            } else {
                match d.action {
                    Help => "Ruztpi Drawen   •   Bantuan",
                    Write => "Tambahkan teks",
                    Open => "Buka papan",
                    SaveAs => "Simpan papan sebagai",
                    Insert => "Sisipkan gambar PNG",
                    Export => "Ekspor tampilan tanpa kisi",
                    _ => "Ruztpi Drawen",
                }
            };
            g.text(x + 12, y + 7, title, 17., WHITE);
            if d.action == Help {
                for (i, s) in [
                    "V   Pilih dan pindahkan       P   Pena       E   Hapus objek",
                    "M   Stabilo      1–5   Ketebalan      Pilih ujung di bawah",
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
            } else if d.confirm {
                g.text(
                    x + 16,
                    y + 44,
                    if matches!(d.action, New | Open | Quit) {
                        "Buang perubahan yang belum disimpan?"
                    } else {
                        "Timpa berkas yang sudah ada?"
                    },
                    17.,
                    INK,
                );
                g.text(x + 16, y + 70, &tail(&d.entry, 53), 14., INK);
            } else {
                g.text(
                    x + 16,
                    y + 37,
                    if d.action == Write {
                        "Teks satu baris • Enter untuk menaruh di papan"
                    } else {
                        "Nama atau lokasi berkas • Tab untuk melengkapi"
                    },
                    15.,
                    INK,
                );
                g.rect((x + 16, y + 61, bw - 32, 29), WHITE);
                g.bevel((x + 16, y + 61, bw - 32, 29), true);
                let end = g.text(x + 22, y + 67, &tail(&d.entry, 46), 16., INK);
                g.rect((end + 1, y + 66, 1, 18), INK);
            }
            for Control(r, a, t) in buttons {
                g.button(r, false);
                g.text(
                    r.0 + 21,
                    r.1 + 6,
                    if d.confirm && a == Accept { "Ya" } else { t },
                    16.,
                    INK,
                );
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
        self.full = true;
        self.message.clear();
        self.mask = None;
        if a == Cancel {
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
            self.dialog = Some(Dialog {
                action: a,
                entry: self.title(),
                at: [0.; 2],
                confirm: true,
            });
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
            Action::Color(i) if self.tool == Tool::Marker => self.marker.color = marker::COLORS[i],
            Width(i) if self.tool == Tool::Marker => self.marker.width = i,
            Transparency(t) => self.marker.style.transparency = t,
            Nib(tip) => self.marker.style.tip = tip,
            Action::Color(i) => self.color = COLORS[i],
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
            Save if self.file.is_some() => match self.board.save(self.file.as_ref().unwrap()) {
                Ok(()) => {
                    self.dirty = false;
                    self.message = "Papan disimpan".into()
                }
                Err(e) => self.message = e.to_string(),
            },
            Save | SaveAs | Open | Insert | Export | Help => {
                let folder = self
                    .file
                    .as_ref()
                    .and_then(|p| p.parent())
                    .map(|p| {
                        if p.as_os_str().is_empty() {
                            PathBuf::from(".")
                        } else {
                            p.to_owned()
                        }
                    })
                    .or_else(|| std::env::var_os("HOME").map(PathBuf::from))
                    .unwrap_or_else(|| ".".into());
                let entry = format!("{}/", folder.to_string_lossy());
                let at = sub(center, [100., 80.]);
                self.dialog = Some(Dialog {
                    action: if a == Save { SaveAs } else { a },
                    entry,
                    at,
                    confirm: false,
                });
            }
            _ => (),
        }
    }
    fn accept(&mut self) -> Result<()> {
        let Some(mut d) = self.dialog.take() else {
            return Ok(());
        };
        if matches!(d.action, New | Quit | Open) && d.confirm {
            self.execute(d.action);
            return Ok(());
        }
        if d.action == Write {
            if !d.entry.trim().is_empty() {
                self.append(Item {
                    at: d.at,
                    color: self.color,
                    size: [16., 21., 28., 38., 54.][self.width],
                    mark: Mark::Label(d.entry),
                })
            }
            return Ok(());
        }
        if d.action == Help {
            return Ok(());
        }
        if d.entry.is_empty() || d.entry.ends_with('/') {
            self.dialog = Some(d);
            return Ok(());
        }
        let mut path = PathBuf::from(&d.entry);
        let ext = if matches!(d.action, Open | SaveAs) {
            "rdrawen"
        } else {
            "png"
        };
        if path.extension().is_none() {
            path.set_extension(ext);
        }
        if matches!(d.action, SaveAs | Export) && path.exists() && !d.confirm {
            d.entry = path.to_string_lossy().into_owned();
            d.confirm = true;
            self.dialog = Some(d);
            return Ok(());
        }
        match d.action {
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
                let img = self.board.image(&path, d.at, 400. / self.board.view.zoom)?;
                self.append(img);
                self.tool = Tool::Pick;
            }
            _ => (),
        }
        Ok(())
    }
    fn zoom(&mut self, pos: Pt, k: f32) {
        self.board.view.zoom_at(
            sub(pos, [LEFT as f32, TOP as f32]),
            self.board.view.zoom * k,
        );
        self.full = true
    }
    pub fn press(&mut self, p: Pt, button: u32, pressure: f32) {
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
        let quick = !self.full && self.damage.is_none() && self.selected.is_none();
        self.message.clear();
        self.full = true;
        self.selected = None;
        let at = self.view().world(p);
        if button == 2 || self.tool == Tool::Pan {
            self.drag = Some(Drag::Pan(sub(p, self.board.view.origin)));
            return;
        }
        if button == 3 || self.tool == Tool::Erase {
            if let Some(i) = self.board.hit(at) {
                self.remove(i)
            }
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
                    confirm: false,
                });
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
            let x = p[0] as i32 - pad;
            let y = p[1] as i32 - pad;
            let extent = pad * 2 + 1;
            if x >= LEFT && y >= TOP && x + extent <= w && y + extent <= h - FOOT {
                Draw {
                    pix: &mut self.pix,
                    font: &self.font,
                }
                .dot(p, radius, self.color);
                self.damage = Some((x, y, extent, extent));
                self.full = false;
            }
        }
        let (color, size) = if self.tool == Tool::Marker {
            let size = marker::WIDTHS[self.marker.width];
            if quick {
                let mut mask = marker::Mask::new(
                    &self.pix,
                    self.marker.color,
                    size * self.board.view.zoom,
                    self.marker.style,
                );
                let pos = self.view().screen(at);
                let (x, y, r, b) = mask.segment(&mut self.pix, pos, pos, pressure, pressure);
                if x >= LEFT && y >= TOP && x + r <= w && y + b <= h - FOOT {
                    self.damage = Some((x, y, r, b));
                    self.full = false;
                    self.mask = Some(mask);
                }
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
        let v = self.view();
        let q = v.world(p);
        let (w, h) = self.size();
        match &mut self.drag {
            None => return,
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
                            let r = if let Some(mask) = &mut self.mask {
                                mask.segment(
                                    &mut self.pix,
                                    a,
                                    add(v.screen(it.at), scale(d, v.zoom)),
                                    prev,
                                    level,
                                )
                            } else {
                                let width = pressure(it.size * v.zoom, (prev + level) * 0.5);
                                Draw {
                                    pix: &mut self.pix,
                                    font: &self.font,
                                }
                                .segment(a, p, width, it.color)
                            };
                            if r.2 > 0
                                && r.3 > 0
                                && r.0 >= LEFT
                                && r.1 >= TOP
                                && r.0 + r.2 <= w
                                && r.1 + r.3 <= h - FOOT
                            {
                                self.damage = Some(match self.damage {
                                    None => r,
                                    Some((x, y, b, c)) => {
                                        let left = x.min(r.0);
                                        let top = y.min(r.1);
                                        (
                                            left,
                                            top,
                                            (x + b).max(r.0 + r.2) - left,
                                            (y + c).max(r.1 + r.3) - top,
                                        )
                                    }
                                });
                                return;
                            }
                        }
                    }
                    Mark::Segment(b) | Mark::Pointer(b) | Mark::Ellipse(b) | Mark::Rectangle(b) => {
                        *b = d
                    }
                    _ => (),
                }
            }
        }
        self.full = true;
    }
    pub fn release(&mut self, p: Pt, button: u32) {
        if button != 1 && button != 2 {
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
        match self.drag.take() {
            Some(Drag::Sketch(it)) => {
                if matches!(it.mark, Mark::Ink(_) | Mark::Highlight { .. })
                    && !self.full
                    && self.board.objects.len() < MAX_ITEMS
                {
                    self.append(it);
                    self.chrome = true;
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
            None => return,
        }
        self.full = true;
    }
    pub fn key(&mut self, sym: u32, ctrl: bool, shift: bool) {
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
            if d.confirm || d.action == Help {
                return;
            }
            if sym == 0xff08 {
                d.entry.pop();
            } else if ctrl && matches!(sym, 97 | 117) {
                d.entry.clear()
            } else if sym == 0xff09 && d.action != Write {
                let (dir, prefix) = d.entry.rsplit_once('/').unwrap_or((".", &d.entry));
                let mut names = std::fs::read_dir(if dir.is_empty() { "/" } else { dir })
                    .into_iter()
                    .flatten()
                    .flatten()
                    .map(|e| e.path())
                    .filter(|p| {
                        p.file_name()
                            .is_some_and(|n| n.to_string_lossy().starts_with(prefix))
                            && (p.is_dir()
                                || p.extension().is_some_and(|ext| {
                                    ext == if matches!(d.action, Open | SaveAs) {
                                        "rdrawen"
                                    } else {
                                        "png"
                                    }
                                }))
                    })
                    .collect::<Vec<_>>();
                names.sort();
                if let Some(path) = names.first() {
                    d.entry = path.to_string_lossy().into_owned();
                    if path.is_dir() {
                        d.entry.push('/')
                    }
                }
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
                '-' => self.action(Less),
                '=' | '+' => self.action(More),
                '0' => self.action(Reset),
                '1'..='5' => self.action(Width(ch as usize - '1' as usize)),
                _ => (),
            }
        }
    }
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
