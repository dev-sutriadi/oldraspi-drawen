use base64::{engine::general_purpose::STANDARD, Engine};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::{Read, Write},
    path::Path,
    rc::Rc,
    sync::atomic::{AtomicU32, Ordering},
};
use tiny_skia::Pixmap;

pub type Result<T> = std::result::Result<T, std::boxed::Box<dyn std::error::Error>>;
pub type Pt = [f32; 2];
pub fn add([x, y]: Pt, [a, b]: Pt) -> Pt {
    [x + a, y + b]
}
pub fn sub([x, y]: Pt, [a, b]: Pt) -> Pt {
    [x - a, y - b]
}
pub fn scale([x, y]: Pt, k: f32) -> Pt {
    [x * k, y * k]
}
fn len([x, y]: Pt) -> f32 {
    (x * x + y * y).sqrt()
}
fn dist(p: Pt, a: Pt, b: Pt) -> f32 {
    let d = sub(b, a);
    let q = sub(p, a);
    let t = ((d[0] * q[0] + d[1] * q[1]) / (d[0] * d[0] + d[1] * d[1]).max(1e-8)).clamp(0., 1.);
    len(sub(q, scale(d, t)))
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Tool {
    Pick,
    Pen,
    Marker,
    Erase,
    Line,
    Arrow,
    Box,
    Oval,
    Text,
    Pan,
    Fill,
}
use Tool::*;
pub const TOOLS: [(Tool, &str, char); 11] = [
    (Pick, "Pilih dan geser", 'v'),
    (Pen, "Pena", 'p'),
    (Marker, "Stabilo", 'm'),
    (Erase, "Hapus objek", 'e'),
    (Fill, "Ember (isi warna)", 'b'),
    (Line, "Garis", 'l'),
    (Arrow, "Panah", 'a'),
    (Box, "Kotak", 'r'),
    (Oval, "Elips", 'o'),
    (Text, "Teks", 't'),
    (Pan, "Geser papan", 'h'),
];
pub const COLORS: [u32; 16] = [
    0x172845, 0x536477, 0x929da8, 0xffffff, 0xb32d47, 0xe85239, 0xf38a25, 0xffc335, 0x77ad38,
    0x188552, 0x008c89, 0x2097d5, 0x2056ae, 0x673ca6, 0xc04890, 0x935331,
];
pub const WIDTHS: [f32; 5] = [1.5, 3., 5., 9., 15.];
pub const MAX_POINTS: usize = 180_000;
pub const MAX_ITEMS: usize = 3000;
const MAX_PIXELS: usize = 3_000_000;

#[derive(Serialize, Deserialize)]
pub struct Photo {
    pub png: String,
    #[serde(skip)]
    pub image: Option<Pixmap>,
}
impl Photo {
    fn decode(data: &[u8], budget: &mut usize) -> Result<Pixmap> {
        if data.len() < 24 || data.len() > 3_000_000 {
            return Err("Ukuran PNG tidak didukung".into());
        }
        let w = u32::from_be_bytes(data[16..20].try_into()?) as usize;
        let h = u32::from_be_bytes(data[20..24].try_into()?) as usize;
        if w > 4096 || h > 4096 || w * h > *budget {
            return Err("Batas gambar 3 megapiksel per papan".into());
        }
        let img = Pixmap::decode_png(data)?;
        *budget -= w * h;
        Ok(img)
    }
}
#[derive(Serialize, Deserialize, Clone)]
pub enum Mark {
    Ink(Vec<[f32; 3]>),
    Highlight {
        points: Vec<[f32; 3]>,
        style: crate::marker::Style,
    },
    Segment(Pt),
    Pointer(Pt),
    Rectangle(Pt),
    Ellipse(Pt),
    Label(String),
    Image(Rc<Photo>),
    /// Bucket fill: runs `[x, y, length]`, each unit `size` wide, counted from `at`.
    Area(Vec<[u16; 3]>),
}
use Mark::*;
#[derive(Serialize, Deserialize, Clone)]
pub struct Item {
    pub at: Pt,
    pub color: u32,
    pub size: f32,
    pub mark: Mark,
}
impl Item {
    pub fn bounds(&self) -> (Pt, Pt) {
        let (mut lo, mut hi) = ([0f32; 2], [0f32; 2]);
        match &self.mark {
            Ink(ps) | Highlight { points: ps, .. } => {
                for p in ps {
                    for i in 0..2 {
                        lo[i] = lo[i].min(p[i]);
                        hi[i] = hi[i].max(p[i]);
                    }
                }
            }
            Segment(d) | Pointer(d) | Rectangle(d) | Ellipse(d) => {
                for i in 0..2 {
                    lo[i] = d[i].min(0.);
                    hi[i] = d[i].max(0.);
                }
            }
            Area(runs) => {
                for &[x, y, n] in runs {
                    hi[0] = hi[0].max((x as f32 + n as f32) * self.size);
                    hi[1] = hi[1].max((y as f32 + 1.) * self.size);
                }
            }
            Label(t) => {
                hi = [
                    t.chars().count() as f32 * self.size * 0.62,
                    self.size * 1.22,
                ]
            }
            Image(p) => {
                if let Some(img) = &p.image {
                    hi = [
                        img.width() as f32 * self.size,
                        img.height() as f32 * self.size,
                    ]
                }
            }
        }
        (add(self.at, lo), add(self.at, hi))
    }
    pub fn hit(&self, pt: Pt, tol: f32) -> bool {
        let d = sub(pt, self.at);
        let t = tol + self.size / 2.;
        match &self.mark {
            Highlight { points, style } => {
                let width = |p: f32| crate::draw::pressure(self.size, p) * 0.5;
                let distance = |q: Pt| match style.tip {
                    crate::marker::Tip::Round => len(q),
                    crate::marker::Tip::Flat => q[0].abs().max(q[1].abs()),
                };
                points
                    .iter()
                    .any(|&[x, y, p]| distance(sub(d, [x, y])) <= tol + width(p))
                    || points.windows(2).any(|pair| {
                        let [x, y, p] = pair[0];
                        let [u, v, q] = pair[1];
                        let step = [u - x, v - y];
                        let offset = sub(d, [x, y]);
                        let axis = match style.tip {
                            crate::marker::Tip::Round => step,
                            crate::marker::Tip::Flat => {
                                step.map(|t| if t == 0. { 0. } else { t.signum() })
                            }
                        };
                        let t = ((offset[0] * axis[0] + offset[1] * axis[1])
                            / (step[0] * axis[0] + step[1] * axis[1]).max(1e-8))
                        .clamp(0., 1.);
                        distance(sub(offset, scale(step, t))) <= tol + width(p + (q - p) * t)
                    })
            }
            Ink(ps) => {
                ps.first().is_some_and(|p| len(sub(d, [p[0], p[1]])) <= t)
                    || ps
                        .windows(2)
                        .any(|p| dist(d, [p[0][0], p[0][1]], [p[1][0], p[1][1]]) <= t)
            }
            Segment(v) | Pointer(v) => dist(d, [0.; 2], *v) <= t,
            Rectangle(v) => {
                let [x, y] = *v;
                let corners = [[0., 0.], [x, 0.], [x, y], [0., y], [0., 0.]];
                corners.windows(2).any(|p| dist(d, p[0], p[1]) <= t)
            }
            Ellipse(v) => {
                let [x, y] = scale(*v, 0.5);
                if x.abs().min(y.abs()) < 0.01 {
                    return dist(d, [0.; 2], *v) <= t;
                }
                let radius = len([(d[0] - x) / x, (d[1] - y) / y]);
                (radius - 1.).abs() * x.abs().min(y.abs()) <= t
            }
            Area(runs) => runs.iter().any(|&[x, y, n]| {
                let (left, top) = (x as f32 * self.size, y as f32 * self.size);
                d[0] >= left
                    && d[0] < left + n as f32 * self.size
                    && d[1] >= top
                    && d[1] < top + self.size
            }),
            _ => {
                let (a, b) = self.bounds();
                (0..2).all(|i| pt[i] >= a[i] - tol && pt[i] <= b[i] + tol)
            }
        }
    }
    pub fn cost(&self) -> (usize, usize, usize) {
        match &self.mark {
            Ink(p) | Highlight { points: p, .. } => (p.len(), 0, 0),
            Area(runs) => (runs.len(), 0, 0),
            Image(p) => (
                0,
                p.image.as_ref().map_or(0, |v| v.data().len() / 4),
                p.png.len(),
            ),
            _ => (0, 0, 0),
        }
    }
}
#[derive(Serialize, Deserialize, Clone)]
pub struct View {
    pub origin: Pt,
    pub zoom: f32,
}
impl Default for View {
    fn default() -> Self {
        Self {
            origin: [0.; 2],
            zoom: 1.,
        }
    }
}
impl View {
    pub fn world(&self, p: Pt) -> Pt {
        scale(sub(p, self.origin), 1. / self.zoom)
    }
    pub fn screen(&self, p: Pt) -> Pt {
        add(scale(p, self.zoom), self.origin)
    }
    pub fn zoom_at(&mut self, p: Pt, k: f32) {
        let w = self.world(p);
        self.zoom = k.clamp(0.125, 6.);
        self.origin = sub(p, scale(w, self.zoom))
    }
}
#[derive(Serialize, Deserialize, Clone)]
pub struct Board {
    pub version: u8,
    pub view: View,
    pub objects: Vec<Rc<Item>>,
}
impl Default for Board {
    fn default() -> Self {
        Self {
            version: 1,
            view: View::default(),
            objects: vec![],
        }
    }
}
impl Board {
    pub fn hit(&self, p: Pt) -> Option<usize> {
        self.objects
            .iter()
            .rposition(|o| o.hit(p, 5. / self.view.zoom))
    }
    /// Every object that one of `points` hits, lowest first.
    pub fn touched(&self, points: &[Pt]) -> Vec<usize> {
        let tol = 5. / self.view.zoom;
        let lo = points
            .iter()
            .fold([f32::MAX; 2], |m, p| [m[0].min(p[0]), m[1].min(p[1])]);
        let hi = points
            .iter()
            .fold([f32::MIN; 2], |m, p| [m[0].max(p[0]), m[1].max(p[1])]);
        let near = |it: &Item| {
            let (a, b) = it.bounds();
            let pad = tol + it.size;
            (0..2).all(|i| a[i] - pad <= hi[i] && b[i] + pad >= lo[i])
        };
        self.objects
            .iter()
            .enumerate()
            .filter(|(_, it)| near(it) && points.iter().any(|&p| it.hit(p, tol)))
            .map(|(i, _)| i)
            .collect()
    }
    pub fn used(&self) -> (usize, usize, usize) {
        self.objects.iter().fold((0, 0, 0), |(a, b, c), it| {
            let (p, q, r) = it.cost();
            (a + p, b + q, c + r)
        })
    }
    pub fn image(&self, path: &Path, at: Pt, max_width: f32) -> Result<Item> {
        let data = read_small(path, 3_000_000)?;
        let (_, pixels, bytes) = self.used();
        if bytes + data.len() * 4 / 3 > 6_000_000 {
            return Err("Data PNG terlalu besar".into());
        }
        let img = Photo::decode(&data, &mut (MAX_PIXELS - pixels))?;
        let size = (max_width / img.width() as f32).min(1.);
        Ok(Item {
            at,
            color: 0,
            size,
            mark: Image(Rc::new(Photo {
                png: STANDARD.encode(data),
                image: Some(img),
            })),
        })
    }
    pub fn load(path: &Path) -> Result<Self> {
        let mut b: Self = serde_json::from_slice(&read_small(path, 16_000_000)?)?;
        let valid = |p: Pt| p.iter().all(|x| x.abs() <= 10_000_000.);
        if b.version != 1
            || !(0.125..=6.).contains(&b.view.zoom)
            || !valid(b.view.origin)
            || b.objects.len() > MAX_ITEMS
            || b.used().0 > MAX_POINTS
            || b.used().2 > 6_000_000
        {
            return Err("Format atau ukuran papan tidak didukung".into());
        }
        let mut budget = MAX_PIXELS;
        for obj in &mut b.objects {
            let it = Rc::make_mut(obj);
            if !valid(it.at) || !(0.001..=160.).contains(&it.size) {
                return Err("Ukuran objek tidak valid".into());
            }
            match &mut it.mark {
                Highlight { style, .. }
                    if !crate::marker::TRANSPARENCIES.contains(&style.transparency)
                        || !crate::marker::WIDTHS.contains(&it.size) =>
                {
                    return Err("Pengaturan stabilo tidak valid".into())
                }
                Ink(ps) | Highlight { points: ps, .. }
                    if ps.is_empty()
                        || ps
                            .iter()
                            .any(|p| !valid([p[0], p[1]]) || !(0.0..=1.).contains(&p[2])) =>
                {
                    return Err("Goresan tidak valid".into())
                }
                Image(pic) => {
                    let pic = Rc::get_mut(pic).ok_or("Gambar tidak valid")?;
                    pic.image = Some(Photo::decode(&STANDARD.decode(&pic.png)?, &mut budget)?)
                }
                Segment(p) | Pointer(p) | Rectangle(p) | Ellipse(p) if !valid(*p) => {
                    return Err("Koordinat tidak valid".into())
                }
                Area(runs) if runs.is_empty() => return Err("Isian tidak valid".into()),
                Label(t) if t.len() > 512 => return Err("Teks terlalu panjang".into()),
                _ => (),
            }
        }
        Ok(b)
    }
    pub fn save(&self, path: &Path) -> Result<()> {
        let data = serde_json::to_vec(self)?;
        if data.len() > 16_000_000 {
            return Err("Papan melebihi 16 MB".into());
        }
        atomic(path, &data)
    }
}
fn read_small(path: &Path, n: u64) -> Result<Vec<u8>> {
    let mut data = vec![];
    fs::File::open(path)?.take(n + 1).read_to_end(&mut data)?;
    if data.len() as u64 > n {
        return Err("Berkas terlalu besar".into());
    }
    Ok(data)
}
pub fn atomic(path: &Path, data: &[u8]) -> Result<()> {
    // One name per write, so two saves in the same folder never meet.
    static WRITES: AtomicU32 = AtomicU32::new(0);
    let n = WRITES.fetch_add(1, Ordering::Relaxed);
    let tmp = path.with_file_name(format!(".rdrawen-{}-{n}.tmp", std::process::id()));
    let mut file = fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(&tmp)?;
    let result = (|| {
        file.write_all(data)?;
        file.sync_all()?;
        fs::rename(&tmp, path)
    })();
    if result.is_err() {
        let _ = fs::remove_file(tmp);
    }
    Ok(result?)
}

// Only share immutable items between revisions. Keep history bounded even with photos.
#[derive(Default)]
pub struct History {
    past: Vec<Vec<Rc<Item>>>,
    future: Vec<Vec<Rc<Item>>>,
}
impl History {
    pub fn record(&mut self, b: &Board) {
        self.future.clear();
        self.past.push(b.objects.clone());
        let mut total = 0;
        let keep = self
            .past
            .iter()
            .rev()
            .take(40)
            .take_while(|s| {
                for o in *s {
                    let (p, q, r) = o.cost();
                    total += p * 12 + q * 4 + r + 128
                }
                total <= 24_000_000
            })
            .count();
        self.past.drain(..self.past.len() - keep);
    }
    pub fn step(&mut self, b: &mut Board, redo: bool) -> bool {
        let (src, dst) = if redo {
            (&mut self.future, &mut self.past)
        } else {
            (&mut self.past, &mut self.future)
        };
        if let Some(items) = src.pop() {
            dst.push(std::mem::replace(&mut b.objects, items));
            true
        } else {
            false
        }
    }
    pub fn available(&self, redo: bool) -> bool {
        if redo {
            !self.future.is_empty()
        } else {
            !self.past.is_empty()
        }
    }
}
