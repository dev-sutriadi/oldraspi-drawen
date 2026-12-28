//! Bucket fill: the area of one colour around a point, stored as horizontal runs.
use crate::draw::Area;
use tiny_skia::Pixmap;

/// How far a channel may differ from the clicked pixel and still belong to the same area.
const TOLERANCE: u8 = 48;

/// Runs `[x, y, length]` in pixels of `pix`, for the area around `seed` inside `bounds`.
/// The area is grown by one pixel so no light fringe stays along anti-aliased lines.
pub fn region(pix: &Pixmap, (left, top, width, height): Area, seed: (i32, i32)) -> Vec<[i32; 3]> {
    let (w, h) = (width.max(0) as usize, height.max(0) as usize);
    let (sx, sy) = (seed.0 - left, seed.1 - top);
    if sx < 0 || sy < 0 || sx >= width || sy >= height {
        return vec![];
    }
    let stride = pix.width() as usize;
    let data = pix.data();
    let rgb = |x: usize, y: usize| {
        let i = ((y + top as usize) * stride + x + left as usize) * 4;
        [data[i], data[i + 1], data[i + 2]]
    };
    let target = rgb(sx as usize, sy as usize);
    let same = |x: usize, y: usize| {
        rgb(x, y)
            .iter()
            .zip(target)
            .all(|(a, b)| a.abs_diff(b) <= TOLERANCE)
    };
    let mut inside = vec![false; w * h];
    let mut todo = vec![(sx as usize, sy as usize)];
    while let Some((x, y)) = todo.pop() {
        if inside[y * w + x] {
            continue;
        }
        let (mut a, mut b) = (x, x + 1);
        while a > 0 && !inside[y * w + a - 1] && same(a - 1, y) {
            a -= 1;
        }
        while b < w && !inside[y * w + b] && same(b, y) {
            b += 1;
        }
        inside[y * w + a..y * w + b].fill(true);
        for n in [y.wrapping_sub(1), y + 1] {
            if n >= h {
                continue;
            }
            let mut open = false;
            for i in a..b {
                let free = !inside[n * w + i] && same(i, n);
                if free && !open {
                    todo.push((i, n));
                }
                open = free;
            }
        }
    }
    let grown = |x: usize, y: usize| {
        inside[y * w + x]
            || (x > 0 && inside[y * w + x - 1])
            || (x + 1 < w && inside[y * w + x + 1])
            || (y > 0 && inside[(y - 1) * w + x])
            || (y + 1 < h && inside[(y + 1) * w + x])
    };
    let mut runs = vec![];
    for y in 0..h {
        let mut x = 0;
        while x < w {
            if !grown(x, y) {
                x += 1;
                continue;
            }
            let start = x;
            while x < w && grown(x, y) {
                x += 1;
            }
            runs.push([left + start as i32, top + y as i32, (x - start) as i32]);
        }
    }
    runs
}
