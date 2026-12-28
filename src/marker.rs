//! Marker geometry and blending shared by X11, document redraws and PNG export.
use crate::{
    board::{add, scale, sub, Pt},
    draw::{pressure, Area},
};
use serde::{Deserialize, Serialize};
use tiny_skia::Pixmap;

pub const COLORS: [u32; 5] = [0xffeb16, 0x54ed62, 0xff68af, 0x47c8ff, 0xff9128];
pub const WIDTHS: [f32; 5] = [8., 16., 24., 32., 40.];
pub const TRANSPARENCIES: [u8; 3] = [25, 50, 75];
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
pub enum Tip {
    Flat,
    Round,
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
pub struct Style {
    pub tip: Tip,
    pub transparency: u8,
}
impl Default for Style {
    fn default() -> Self {
        Self {
            tip: Tip::Flat,
            transparency: 50,
        }
    }
}
pub struct Settings {
    pub style: Style,
    pub color: u32,
    pub width: usize,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            style: Style::default(),
            color: COLORS[0],
            width: 2,
        }
    }
}

// One bit per display pixel, allocated only while rasterizing a single stroke.
// A point already tinted by this stroke keeps its color, including at crossings.
pub struct Mask {
    covered: Vec<u8>,
    factor: [u16; 3],
    style: Style,
    width: f32,
}
impl Mask {
    pub fn new(pix: &Pixmap, color: u32, width: f32, style: Style) -> Self {
        let factor = [16, 8, 0].map(|s| {
            let channel = (color >> s) & 255;
            let t = style.transparency as u32;
            ((t * 255 + (100 - t) * channel + 50) / 100) as u16
        });
        Self {
            covered: vec![0; (pix.data().len() / 4).div_ceil(8)],
            factor,
            style,
            width,
        }
    }

    // Fill the swept nib with horizontal spans. The two ends are squares or
    // disks. Connecting their silhouettes gives continuous pressure variation.
    pub fn segment(&mut self, pix: &mut Pixmap, a: Pt, b: Pt, pa: f32, pb: f32) -> Area {
        let ra = (pressure(self.width, pa) * 0.5).max(0.71);
        let rb = (pressure(self.width, pb) * 0.5).max(0.71);
        let w = pix.width() as i32;
        let h = pix.height() as i32;
        let left = ((a[0] - ra).min(b[0] - rb).floor() as i32).clamp(0, w);
        let top = ((a[1] - ra).min(b[1] - rb).floor() as i32).clamp(0, h);
        let right = ((a[0] + ra).max(b[0] + rb).ceil() as i32).clamp(0, w);
        let bottom = ((a[1] + ra).max(b[1] + rb).ceil() as i32).clamp(0, h);
        let area = (left, top, right - left, bottom - top);
        if right <= left || bottom <= top {
            return area;
        }
        let [dx, dy] = sub(b, a);
        let edges = match self.style.tip {
            Tip::Flat => {
                // The silhouette can change corners as the pressure changes.
                [[1., 1.], [-1., -1.], [1., -1.], [-1., 1.]]
            }
            Tip::Round => {
                let l2 = dx * dx + dy * dy;
                let dr = ra - rb;
                if l2 <= dr * dr {
                    [[0.; 2]; 4]
                } else {
                    let base = scale([dx, dy], dr / l2);
                    let perp = scale([-dy, dx], (l2 - dr * dr).sqrt() / l2);
                    [add(base, perp), sub(base, perp), [0.; 2], [0.; 2]]
                }
            }
        }
        .map(|n| (add(a, scale(n, ra)), add(b, scale(n, rb))));
        let buf = pix.data_mut();
        for y in top..bottom {
            let row = y as f32 + 0.5;
            let (mut lo, mut hi) = (f32::INFINITY, f32::NEG_INFINITY);
            for (p, r) in [(a, ra), (b, rb)] {
                let d = (row - p[1]).abs();
                if d <= r {
                    let half = if self.style.tip == Tip::Flat {
                        r
                    } else {
                        (r * r - d * d).sqrt()
                    };
                    lo = lo.min(p[0] - half);
                    hi = hi.max(p[0] + half);
                }
            }
            for ([x0, y0], [x1, y1]) in edges {
                if y0 != y1 && row >= y0.min(y1) && row <= y0.max(y1) {
                    let x = x0 + (row - y0) / (y1 - y0) * (x1 - x0);
                    lo = lo.min(x);
                    hi = hi.max(x)
                }
            }
            if lo > hi {
                continue;
            }
            let start = (lo.round() as i32).clamp(left, right);
            let end = (hi.round() as i32).clamp(left, right);
            for x in start..end {
                let i = (y * w + x) as usize;
                let bit = 1 << (i & 7);
                let byte = &mut self.covered[i >> 3];
                if *byte & bit != 0 {
                    continue;
                }
                *byte |= bit;
                // Multiply keeps black lettering intact. Alpha controls the strength.
                for (channel, f) in buf[i * 4..i * 4 + 3].iter_mut().zip(self.factor) {
                    *channel = ((u16::from(*channel) * f + 127) / 255) as u8;
                }
            }
        }
        area
    }
    pub fn stroke(&mut self, pix: &mut Pixmap, at: Pt, zoom: f32, points: &[[f32; 3]]) {
        let Some(first) = points.first() else { return };
        let mut prev = at;
        let mut level = first[2];
        for &[x, y, p] in points {
            let next = add(at, scale([x, y], zoom));
            self.segment(pix, prev, next, level, p);
            prev = next;
            level = p;
        }
    }
}
