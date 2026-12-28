//! Bucket fill: the area of one colour around a point, stored as horizontal runs.
use crate::draw::Area;
use tiny_skia::Pixmap;

/// How far a channel may differ from the clicked pixel and still belong to the same area.
const TOLERANCE: u8 = 48;

/// Runs `[x, y, length]` in pixels of `pix`, for the area around `seed` inside `bounds`.
/// The area is grown by one pixel so no light fringe stays along anti-aliased lines.
/// `through` is a colour that counts as background, such as the grid dots on white.
pub fn region(
    pix: &Pixmap,
    (left, top, width, height): Area,
    seed: (i32, i32),
    through: Option<[u8; 3]>,
) -> Vec<[i32; 3]> {
    let (w, h) = (width.max(0) as usize, height.max(0) as usize);
    let (sx, sy) = (seed.0 - left, seed.1 - top);
    if sx < 0 || sy < 0 || sx >= width || sy >= height {
        return vec![];
    }
    let stride = pix.width() as usize;
    // One word per pixel: most pixels are exactly the clicked colour or plainly not.
    let data: &[[u8; 4]] = pix.data().as_chunks().0;
    let row = |y: usize| {
        let at = (y + top as usize) * stride + left as usize;
        &data[at..at + w]
    };
    let target = row(sy as usize)[sx as usize];
    let through = through
        .filter(|_| target[..3] == [255; 3])
        .map(|[r, g, b]| [r, g, b, 255]);
    let close = |p: [u8; 4]| {
        p == target
            || Some(p) == through
            || (p[0].abs_diff(target[0]) <= TOLERANCE
                && p[1].abs_diff(target[1]) <= TOLERANCE
                && p[2].abs_diff(target[2]) <= TOLERANCE)
    };
    // Spans of each row that belong to the area, filled from the seed outwards.
    let mut spans: Vec<Vec<(usize, usize)>> = vec![vec![]; h];
    let mut done = vec![false; w * h];
    let mut todo = vec![(sx as usize, sy as usize)];
    while let Some((x, y)) = todo.pop() {
        if done[y * w + x] {
            continue;
        }
        let line = row(y);
        let a = line[..x]
            .iter()
            .rposition(|&p| !close(p))
            .map_or(0, |i| i + 1);
        let b = line[x..]
            .iter()
            .position(|&p| !close(p))
            .map_or(w, |i| x + i);
        done[y * w + a..y * w + b].fill(true);
        spans[y].push((a, b));
        for n in [y.wrapping_sub(1), y + 1] {
            if n >= h {
                continue;
            }
            let mut open = false;
            for (i, (&p, &seen)) in row(n)[a..b]
                .iter()
                .zip(&done[n * w + a..n * w + b])
                .enumerate()
            {
                let free = !seen && close(p);
                if free && !open {
                    todo.push((a + i, n));
                }
                open = free;
            }
        }
    }
    // Growing by a pixel: every span one wider, joined with the spans above and below.
    let mut runs = vec![];
    let mut near: Vec<(usize, usize)> = vec![];
    for y in 0..h {
        near.clear();
        near.extend(
            spans[y]
                .iter()
                .map(|&(a, b)| (a.saturating_sub(1), (b + 1).min(w))),
        );
        if y > 0 {
            near.extend_from_slice(&spans[y - 1]);
        }
        if y + 1 < h {
            near.extend_from_slice(&spans[y + 1]);
        }
        near.sort_unstable();
        let mut joined: Option<(usize, usize)> = None;
        for &(a, b) in &near {
            match &mut joined {
                Some(run) if a <= run.1 => run.1 = run.1.max(b),
                _ => {
                    if let Some((a, b)) = joined.replace((a, b)) {
                        runs.push([left + a as i32, top + y as i32, (b - a) as i32]);
                    }
                }
            }
        }
        if let Some((a, b)) = joined {
            runs.push([left + a as i32, top + y as i32, (b - a) as i32]);
        }
    }
    runs
}
