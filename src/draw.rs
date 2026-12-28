use crate::board::*;
use ab_glyph::{point, Font, FontArc, PxScale, ScaleFont};
use std::fs;
use tiny_skia::*;
pub type Area = (i32, i32, i32, i32);
pub const WHITE: u32 = 0xffffff;
pub const NAVY: u32 = 0x15366a;
pub const FACE: u32 = 0xd9d8d2;
pub const INK: u32 = 0x14263c;
pub const BLUE: u32 = 0x1456a0;
pub const GRID: [u8; 3] = [188, 204, 219];
pub fn fonts() -> Result<FontArc> {
    let bytes = [
        "/usr/share/fonts/ttf-dejavu/DejaVuSans.ttf",
        "/usr/share/fonts/dejavu/DejaVuSans.ttf",
        "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
        "/usr/share/fonts/TTF/DejaVuSans.ttf",
    ]
    .iter()
    .find_map(|path| fs::read(path).ok())
    .ok_or("Pasang font-dejavu terlebih dahulu")?;
    Ok(FontArc::try_from_vec(bytes)?)
}
fn paint(c: u32) -> Paint<'static> {
    let mut p = Paint::default();
    p.set_color_rgba8((c >> 16) as u8, (c >> 8) as u8, c as u8, 255);
    p
}
pub struct Draw<'a> {
    pub pix: &'a mut Pixmap,
    pub font: &'a FontArc,
}
impl Draw<'_> {
    pub fn rect(&mut self, (x, y, w, h): Area, c: u32) {
        if let Some(r) = Rect::from_xywh(x as f32, y as f32, w as f32, h as f32) {
            self.pix
                .fill_rect(r, &paint(c), Transform::identity(), None)
        }
    }
    pub fn frame(&mut self, (x, y, w, h): Area, c: u32) {
        self.rect((x, y, w, 1), c);
        self.rect((x, y, 1, h), c);
        self.rect((x + w - 1, y, 1, h), c);
        self.rect((x, y + h - 1, w, 1), c);
    }
    pub fn bevel(&mut self, r: Area, down: bool) {
        let (x, y, w, h) = r;
        let (a, b) = if down {
            (0x686c71, WHITE)
        } else {
            (WHITE, 0x656970)
        };
        self.frame(r, b);
        self.rect((x, y, w - 1, 1), a);
        self.rect((x, y, 1, h - 1), a);
    }
    pub fn button(&mut self, r: Area, down: bool) {
        self.rect(r, if down { 0xb8d2ee } else { FACE });
        self.bevel(r, down)
    }
    pub fn text(&mut self, x: i32, y: i32, t: &str, size: f32, c: u32) -> i32 {
        let f = self.font.as_scaled(PxScale::from(size));
        let mut pen = x as f32;
        let width = self.pix.width() as i32;
        let height = self.pix.height() as i32;
        for ch in t.chars() {
            let mut g = f.scaled_glyph(ch);
            let adv = f.h_advance(g.id);
            g.position = point(pen.round(), y as f32 + f.ascent().round());
            if pen > width as f32 {
                break;
            }
            if pen + size >= 0. {
                if let Some(out) = self.font.outline_glyph(g) {
                    let b = out.px_bounds();
                    out.draw(|dx, dy, a| {
                        let x = b.min.x as i32 + dx as i32;
                        let y = b.min.y as i32 + dy as i32;
                        if x >= 0 && x < width && y >= 0 && y < height {
                            let pos = (y * width + x) as usize * 4;
                            let buf = &mut self.pix.data_mut()[pos..pos + 3];
                            for (v, s) in buf.iter_mut().zip([16, 8, 0]) {
                                *v = (*v as f32 * (1. - a) + ((c >> s) & 255) as f32 * a + 0.5)
                                    as u8;
                            }
                        }
                    });
                }
            }
            pen += adv;
        }
        pen.round() as i32
    }
    pub fn dot(&mut self, [x, y]: Pt, r: f32, c: u32) {
        if let Some(path) = PathBuilder::from_circle(x, y, r) {
            self.pix.fill_path(
                &path,
                &paint(c),
                FillRule::Winding,
                Transform::identity(),
                None,
            )
        }
    }
    fn stroke(&mut self, path: Path, w: f32, c: u32) {
        let style = Stroke {
            width: w.max(0.6),
            line_cap: LineCap::Round,
            line_join: LineJoin::Round,
            ..Default::default()
        };
        self.pix
            .stroke_path(&path, &paint(c), &style, Transform::identity(), None);
    }
    pub fn line(&mut self, a: Pt, b: Pt, w: f32, c: u32) {
        let mut pb = PathBuilder::new();
        pb.move_to(a[0], a[1]);
        pb.line_to(b[0], b[1]);
        if let Some(p) = pb.finish() {
            self.stroke(p, w, c)
        }
    }
    pub fn arrow(&mut self, a: Pt, b: Pt, w: f32, c: u32) {
        self.line(a, b, w, c);
        let [x, y] = sub(b, a);
        let len = (x * x + y * y).sqrt();
        if len < 1. {
            return;
        }
        let d = scale([x, y], (w * 3.8).max(9.).min(len * 0.6) / len);
        let base = sub(b, d);
        let side = scale([-d[1], d[0]], 0.48);
        self.line(add(base, side), b, w, c);
        self.line(sub(base, side), b, w, c);
    }
    pub fn segment(&mut self, a: Pt, b: Pt, w: f32, c: u32) -> Area {
        self.line(a, b, w, c);
        let margin = (w / 2.).ceil() as i32 + 2;
        (
            a[0].min(b[0]).floor() as i32 - margin,
            a[1].min(b[1]).floor() as i32 - margin,
            (a[0] - b[0]).abs().ceil() as i32 + 2 * margin + 1,
            (a[1] - b[1]).abs().ceil() as i32 + 2 * margin + 1,
        )
    }
    pub fn item(&mut self, v: &View, it: &Item) {
        let a = v.screen(it.at);
        let end = |p| add(a, scale(p, v.zoom));
        let c = it.color;
        let w = it.size * v.zoom;
        let (lo, hi) = it.bounds();
        let [x, y] = v.screen(lo);
        let [r, b] = v.screen(hi);
        if r < -w * 5.
            || b < -w * 5.
            || x > self.pix.width() as f32 + w * 5.
            || y > self.pix.height() as f32 + w * 5.
        {
            return;
        }
        match &it.mark {
            Mark::Area(runs) => {
                let (pw, ph) = (self.pix.width() as i32, self.pix.height() as i32);
                let rgb = [(c >> 16) as u8, (c >> 8) as u8, c as u8, 255];
                let data = self.pix.data_mut();
                for &[x, y, n] in runs {
                    let edge = |o: f32, k: u32, max: i32| {
                        ((o + k as f32 * w).round() as i32).clamp(0, max)
                    };
                    let (left, right) = (
                        edge(a[0], x.into(), pw),
                        edge(a[0], u32::from(x) + u32::from(n), pw),
                    );
                    for row in edge(a[1], y.into(), ph)..edge(a[1], u32::from(y) + 1, ph) {
                        let from = (row * pw + left) as usize * 4;
                        let to = (row * pw + right) as usize * 4;
                        for p in data[from..to].chunks_exact_mut(4) {
                            p.copy_from_slice(&rgb);
                        }
                    }
                }
            }
            Mark::Highlight { points, style } => {
                let mut mask = crate::marker::Mask::new(self.pix, c, w, *style);
                mask.stroke(self.pix, a, v.zoom, points)
            }
            Mark::Ink(pts) => {
                if let Some(p) = pts.first() {
                    self.dot(a, pressure(w, p[2]) * 0.5, c)
                }
                for pair in pts.windows(2) {
                    let [p, q] = [pair[0], pair[1]];
                    let start = end([p[0], p[1]]);
                    let stop = end([q[0], q[1]]);
                    self.line(start, stop, pressure(w, (q[2] + p[2]) * 0.5), c);
                }
            }
            Mark::Segment(d) => self.line(a, end(*d), w, c),
            Mark::Pointer(d) => self.arrow(a, end(*d), w, c),
            Mark::Rectangle(_) | Mark::Ellipse(_) => {
                if let Some(rect) = Rect::from_ltrb(x, y, r, b) {
                    let path = if matches!(it.mark, Mark::Ellipse(_)) {
                        PathBuilder::from_oval(rect)
                    } else {
                        Some(PathBuilder::from_rect(rect))
                    };
                    if let Some(path) = path {
                        self.stroke(path, w, c)
                    }
                } else {
                    self.line([x, y], [r, b], w, c)
                }
            }
            Mark::Label(t) => {
                self.text(x.round() as i32, y.round() as i32, t, w, c);
            }
            Mark::Image(p) => {
                if let Some(pic) = &p.image {
                    let tr = Transform::from_row(w, 0., 0., w, x, y);
                    self.pix.draw_pixmap(
                        0,
                        0,
                        pic.as_ref(),
                        &PixmapPaint {
                            quality: FilterQuality::Bilinear,
                            ..Default::default()
                        },
                        tr,
                        None,
                    );
                }
            }
        }
    }
    pub fn board(&mut self, b: &Board, v: &View, grid: bool, skip: Option<usize>) {
        self.pix.fill(Color::WHITE);
        if grid {
            let mut step = 24. * v.zoom;
            while step < 14. {
                step *= 2.
            }
            let mut y = v.origin[1].rem_euclid(step);
            while y < self.pix.height() as f32 {
                let mut x = v.origin[0].rem_euclid(step);
                while x < self.pix.width() as f32 {
                    let idx = (y as usize * self.pix.width() as usize + x as usize) * 4;
                    self.pix.data_mut()[idx..idx + 3].copy_from_slice(&GRID);
                    x += step;
                }
                y += step;
            }
        }
        for (i, it) in b.objects.iter().enumerate() {
            if Some(i) != skip {
                self.item(v, it)
            }
        }
    }
}
pub fn pressure(w: f32, p: f32) -> f32 {
    (w * (0.12 + p.clamp(0., 1.) * 0.88)).max(0.7)
}
