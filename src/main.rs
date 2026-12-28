mod board;
mod draw;
mod fill;
mod marker;
mod pen;
mod ui;
use board::Result;
use std::{
    path::PathBuf,
    time::{Duration, Instant},
};
use tiny_skia::Pixmap;
use ui::{Action, App};
use x11rb::{
    connection::Connection,
    protocol::{xproto::*, Event},
    wrapper::ConnectionExt as _,
};
const FRAME: Duration = Duration::from_millis(25);
x11rb::atom_manager! {pub Atoms: AtomsCookie{WM_PROTOCOLS,WM_DELETE_WINDOW,_NET_WM_NAME,_NET_WM_ICON,UTF8_STRING,WM_NORMAL_HINTS,WM_SIZE_HINTS,}}
fn send(
    c: &impl Connection,
    win: u32,
    gc: u32,
    app: &mut App,
    depth: u8,
    bpp: usize,
) -> Result<()> {
    app.compose();
    if app.full {
        app.render()
    }
    let mut updates = vec![];
    updates.extend(app.damage.take());
    updates.append(&mut app.strips);
    if app.status {
        updates.extend(app.render_status());
    }
    for (x, y, w, h) in updates {
        let row = (w as usize * bpp + 3) & !3;
        let rows = (60000 / row).max(1).min(h as usize);
        let mut buf = vec![0; rows * row];
        for j in (0..h as usize).step_by(rows) {
            let n = rows.min(h as usize - j);
            for i in 0..n {
                let pos = ((y as usize + j + i) * app.pix.width() as usize + x as usize) * 4;
                let src = &app.pix.data()[pos..pos + w as usize * 4];
                let dest = &mut buf[i * row..(i + 1) * row];
                if bpp == 2 {
                    for (p, q) in src.chunks_exact(4).zip(dest.chunks_exact_mut(2)) {
                        q.copy_from_slice(&rgb565(p).to_le_bytes());
                    }
                } else {
                    for (p, q) in src.chunks_exact(4).zip(dest.chunks_exact_mut(4)) {
                        q.copy_from_slice(&[p[2], p[1], p[0], 0])
                    }
                }
            }
            c.put_image(
                ImageFormat::Z_PIXMAP,
                win,
                gc,
                w as u16,
                n as u16,
                x as i16,
                (y + j as i32) as i16,
                0,
                depth,
                &buf[..n * row],
            )?;
        }
    }
    Ok(())
}
fn rgb565(p: &[u8]) -> u16 {
    ((p[0] as u16 & 248) << 8) | ((p[1] as u16 & 252) << 3) | (p[2] as u16 >> 3)
}
/// `_NET_WM_ICON` data for the title bar and the taskbar: 16x16 and 32x32.
fn window_icon() -> Vec<u32> {
    let mut out = vec![];
    for (side, argb) in [
        (16, &include_bytes!("../assets/icon-16.argb")[..]),
        (32, &include_bytes!("../assets/icon-32.argb")[..]),
    ] {
        out.extend([side, side]);
        out.extend(argb.as_chunks().0.iter().map(|&p| u32::from_le_bytes(p)));
    }
    out
}
fn desktop(mut app: App) -> Result<()> {
    let (c, num) = x11rb::connect(None)?;
    let screen = &c.setup().roots[num];
    let win = c.generate_id()?;
    let gc = c.generate_id()?;
    let depth = screen.root_depth;
    let fmt = c
        .setup()
        .pixmap_formats
        .iter()
        .find(|p| p.depth == depth)
        .ok_or("Format X11")?;
    let bpp = match (depth, fmt.bits_per_pixel) {
        (16, 16) => 2,
        (24 | 32, 32) => 4,
        _ => return Err("Gunakan X11 16 atau 24 bit".into()),
    };
    let (w, h) = (
        screen.width_in_pixels.saturating_sub(20).clamp(540, 1050),
        screen.height_in_pixels.saturating_sub(68).clamp(336, 720),
    );
    app.pix = Pixmap::new(w.into(), h.into()).ok_or("Layar terlalu besar")?;
    let atoms = Atoms::new(&c)?.reply()?;
    let events = EventMask::EXPOSURE | EventMask::STRUCTURE_NOTIFY | EventMask::KEY_PRESS;
    c.create_window(
        depth,
        win,
        screen.root,
        0,
        0,
        w,
        h,
        0,
        WindowClass::INPUT_OUTPUT,
        0,
        &CreateWindowAux::new()
            .event_mask(events)
            .background_pixel(screen.white_pixel),
    )?
    .check()?;
    c.create_gc(gc, win, &CreateGCAux::new())?;
    c.change_property32(
        PropMode::REPLACE,
        win,
        atoms.WM_PROTOCOLS,
        AtomEnum::ATOM,
        &[atoms.WM_DELETE_WINDOW],
    )?;
    c.change_property8(
        PropMode::REPLACE,
        win,
        AtomEnum::WM_CLASS,
        AtomEnum::STRING,
        b"rdrawen\0Rdrawen\0",
    )?;
    c.change_property32(
        PropMode::REPLACE,
        win,
        atoms._NET_WM_ICON,
        AtomEnum::CARDINAL,
        &window_icon(),
    )?;
    let mut hints = [0; 18];
    hints[0] = 16 | 32;
    hints[5] = 540;
    hints[6] = 336;
    hints[7] = 2048;
    hints[8] = 1400;
    c.change_property32(
        PropMode::REPLACE,
        win,
        atoms.WM_NORMAL_HINTS,
        atoms.WM_SIZE_HINTS,
        &hints,
    )?;
    let config = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")));
    if let Some(dir) = config {
        app.use_swatches(dir.join("rdrawen/palet.json"));
    }
    let mut pen = pen::Pen::default();
    let xi = std::env::var_os("RDRAWEN_CORE").is_none() && pen.enable(&c, win).is_ok();
    if !xi {
        c.change_window_attributes(
            win,
            &ChangeWindowAttributesAux::new().event_mask(
                events
                    | EventMask::BUTTON_PRESS
                    | EventMask::BUTTON_RELEASE
                    | EventMask::BUTTON1_MOTION
                    | EventMask::BUTTON2_MOTION
                    | EventMask::POINTER_MOTION,
            ),
        )?;
    }
    app.tablet = xi && pen.connected();
    let first = c.setup().min_keycode;
    let keyboard = || c.get_keyboard_mapping(first, c.setup().max_keycode - first + 1);
    let mut map = keyboard()?.reply()?;
    c.map_window(win)?;
    let mut title = String::new();
    let mut shown = Instant::now() - FRAME;
    while !app.close {
        let pending =
            app.full || app.status || app.damage.is_some() || !app.strips.is_empty() || app.stale;
        // At most one screen update per frame; samples that arrive meanwhile are all kept.
        let wait = FRAME.saturating_sub(shown.elapsed());
        let mut queued = None;
        if pending && !wait.is_zero() {
            std::thread::sleep(wait);
            queued = c.poll_for_event()?;
        }
        if pending && queued.is_none() {
            shown = Instant::now();
            let t = app.title();
            if title != t {
                c.change_property8(
                    PropMode::REPLACE,
                    win,
                    AtomEnum::WM_NAME,
                    AtomEnum::STRING,
                    t.as_bytes(),
                )?;
                c.change_property8(
                    PropMode::REPLACE,
                    win,
                    atoms._NET_WM_NAME,
                    atoms.UTF8_STRING,
                    t.as_bytes(),
                )?;
                title = t;
            }
            send(&c, win, gc, &mut app, depth, bpp)?;
            c.flush()?;
        }
        let mut event = match queued {
            Some(event) => event,
            None => c.wait_for_event()?,
        };
        for _count in 0..128 {
            match event {
                Event::Expose(e) if e.count == 0 => {
                    app.damage = Some((0, 0, app.pix.width() as i32, app.pix.height() as i32))
                }
                Event::ConfigureNotify(e) => {
                    let (w, h) = (
                        e.width.clamp(540, 2048) as u32,
                        e.height.clamp(336, 1400) as u32,
                    );
                    if (w, h) != (app.pix.width(), app.pix.height()) {
                        app.pix = Pixmap::new(w, h).ok_or("Ukuran layar")?;
                        app.full = true
                    }
                }
                Event::ClientMessage(e)
                    if e.type_ == atoms.WM_PROTOCOLS
                        && e.data.as_data32()[0] == atoms.WM_DELETE_WINDOW =>
                {
                    app.action(Action::Quit)
                }
                Event::DestroyNotify(_) => return Ok(()),
                Event::MappingNotify(_) => map = keyboard()?.reply()?,
                Event::KeyPress(e) => {
                    let ctrl = e.state.contains(KeyButMask::CONTROL);
                    let shift = e.state.contains(KeyButMask::SHIFT);
                    let stride = map.keysyms_per_keycode as usize;
                    let base = e.detail.saturating_sub(first) as usize * stride;
                    if let Some(&k) = map.keysyms.get(base) {
                        let shifted = if (97..=122).contains(&k) {
                            shift ^ e.state.contains(KeyButMask::LOCK)
                        } else {
                            shift
                        };
                        let sym = if shifted && stride > 1 {
                            map.keysyms[base + 1]
                        } else {
                            0
                        };
                        app.key(if sym == 0 { k } else { sym }, ctrl, shift)
                    }
                }
                Event::XinputHierarchy(_) if xi => {
                    pen.scan(&c)?;
                    app.tablet = pen.connected();
                    app.full = true
                }
                Event::XinputMotion(ref e)
                | Event::XinputButtonPress(ref e)
                | Event::XinputButtonRelease(ref e)
                    if xi =>
                {
                    let pos = [e.event_x as f32 / 65536., e.event_y as f32 / 65536.];
                    let level = pen.sample(e.sourceid, &e.valuator_mask, &e.axisvalues);
                    match event {
                        Event::XinputMotion(_) => app.motion(pos, level),
                        Event::XinputButtonPress(_) => app.press(pos, e.detail, level),
                        _ => app.release(pos, e.detail),
                    }
                }
                Event::ButtonPress(e) if !xi => {
                    app.press([e.event_x as f32, e.event_y as f32], e.detail.into(), 1.)
                }
                Event::ButtonRelease(e) if !xi => {
                    app.release([e.event_x as f32, e.event_y as f32], e.detail.into())
                }
                Event::MotionNotify(e) if !xi => {
                    app.motion([e.event_x as f32, e.event_y as f32], 1.)
                }
                Event::Error(e) => return Err(format!("X11 {e:?}").into()),
                _ => (),
            }
            if app.close || _count == 127 {
                break;
            }
            let Some(next) = c.poll_for_event()? else {
                break;
            };
            event = next;
        }
    }
    Ok(())
}
fn main() -> Result<()> {
    let mut args = std::env::args_os().skip(1);
    let first = args.next();
    if first.as_deref() == Some("--version".as_ref()) {
        println!("Ruztpi Drawen {}", env!("CARGO_PKG_VERSION"));
        return Ok(());
    }
    if first.as_deref() == Some("--help".as_ref()) {
        println!("rdrawen [papan.rdrawen]\nrdrawen --render papan.rdrawen hasil.png\nrdrawen --preview papan.rdrawen layar.png");
        return Ok(());
    }
    let mut app = App::new(1004, 632)?;
    if let Some(arg) = first {
        if arg == "--preview" || arg == "--render" {
            app.open(args.next().ok_or("Nama papan diperlukan")?.into())?;
            let dest = PathBuf::from(args.next().ok_or("Nama PNG diperlukan")?);
            if dest.exists() {
                return Err("Berkas keluaran sudah ada".into());
            }
            if arg == "--preview" {
                // Show the marker controls for boards whose final object is a highlight.
                if app
                    .board
                    .objects
                    .last()
                    .is_some_and(|obj| matches!(obj.mark, board::Mark::Highlight { .. }))
                {
                    app.action(Action::Use(board::Tool::Marker));
                }
                app.render();
                return board::atomic(&dest, &app.pix.encode_png()?);
            }
            return app.export(&dest);
        }
        app.open(arg.into())?;
    }
    desktop(app)
}
#[cfg(test)]
mod tests;
