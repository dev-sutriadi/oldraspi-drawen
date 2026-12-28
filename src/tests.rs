use super::*;
use board::{Board, Mark, Tool, View};
use std::{fs, path::Path};
use ui::Action::*;

fn app() -> App {
    App::new(800, 500).unwrap()
}
fn stroke(a: &mut App) {
    a.press([150., 130.], 1, 0.1);
    a.motion([190., 145.], 0.5);
    a.motion([235., 170.], 1.);
    a.release([235., 170.], 1);
}
#[test]
fn ink_update_equals_full_render() {
    let mut a = app();
    a.render();
    a.damage = None;
    stroke(&mut a);
    assert!(!a.full && a.status);
    let (_, _, w, h) = a.damage.unwrap();
    assert!(w < 110 && h < 70);
    a.render_status();
    let quick = a.pix.clone();
    a.render();
    assert!(quick.data() == a.pix.data());
    let Mark::Ink(ps) = &a.board.objects[0].mark else {
        panic!()
    };
    assert_eq!(ps[1][2], 0.5);
    assert!(draw::pressure(10., 0.1) < draw::pressure(10., 0.8));
}
#[test]
fn undo_redo_erase_move() {
    let mut a = app();
    stroke(&mut a);
    let start = a.board.objects[0].at;
    a.action(Use(Tool::Pick));
    a.press([150., 130.], 1, 1.);
    a.release([185., 160.], 1);
    assert_ne!(a.board.objects[0].at, start);
    a.action(Undo);
    assert_eq!(a.board.objects[0].at, start);
    a.action(Redo);
    a.press([185., 160.], 3, 1.);
    assert!(a.board.objects.is_empty());
    a.action(Undo);
    assert_eq!(a.board.objects.len(), 1);
}
#[test]
fn zoom_keeps_anchor() {
    let mut v = View::default();
    let p = [300., 285.];
    v.zoom_at(p, 3.);
    assert_eq!(p, v.screen(p));
    v.zoom_at(p, 0.);
    assert!(v.zoom > 0.);
}
#[test]
fn shapes_draw_in_both_directions() {
    let mut a = app();
    for t in [Tool::Line, Tool::Arrow, Tool::Box, Tool::Oval] {
        a.action(Use(t));
        a.press([300., 300.], 1, 1.);
        a.release([100., 100.], 1);
        let (lo, hi) = a.board.objects.last().unwrap().bounds();
        assert_eq!(lo, [52., 56.]);
        assert_eq!(hi, [252., 256.])
    }
    a.render();
}
#[test]
fn cancel_preserves_unsaved_work() {
    let mut a = app();
    stroke(&mut a);
    a.action(Quit);
    assert!(!a.close);
    a.action(Cancel);
    a.action(New);
    a.action(Cancel);
    assert_eq!(a.board.objects.len(), 1);
    a.action(New);
    a.key('t' as u32, false, false); // "Tidak": discard
    assert!(a.board.objects.is_empty());
}
#[test]
fn board_png_roundtrip() -> Result<()> {
    let dir = std::env::temp_dir().join(format!("rdrawen-tests-{}", std::process::id()));
    fs::create_dir(&dir)?;
    let path = dir.join("a.rdrawen");
    let img = dir.join("a.png");
    let mut a = app();
    a.open(PathBuf::from("examples/siklus-air.rdrawen"))?;
    a.export(&img)?;
    let png = Pixmap::load_png(&img)?;
    assert_eq!((png.width(), png.height()), (752, 390));
    let pic = a.board.image(&img, [5., 15.], 240.)?;
    a.board.objects.push(pic.into());
    a.board.save(&path)?;
    fs::remove_file(&img)?;
    let b = Board::load(&path)?;
    assert_eq!(b.objects.len(), a.board.objects.len());
    assert_eq!(b.used().1, 752 * 390);
    a.board = b;
    a.export(&img)?;
    fs::remove_dir_all(dir)?;
    Ok(())
}
#[test]
fn reject_invalid_board() {
    let mut a = app();
    stroke(&mut a);
    assert!(a.open(Path::new("Cargo.toml").into()).is_err());
    assert_eq!(a.board.objects.len(), 1);
}
#[test]
fn display_colors() {
    assert_eq!(rgb565(&[255, 0, 0]), 0xf800);
    assert_eq!(rgb565(&[0, 255, 0]), 0x07e0);
    assert_eq!(rgb565(&[0, 0, 255]), 31);
}

fn rgb(p: &Pixmap, x: usize, y: usize) -> [u8; 3] {
    let i = (y * p.width() as usize + x) * 4;
    p.data()[i..i + 3].try_into().unwrap()
}
#[test]
fn marker_transparency_preserves_text_and_does_not_pool() {
    let mut blue = vec![];
    for t in marker::TRANSPARENCIES {
        let mut pic = Pixmap::new(96, 60).unwrap();
        pic.fill(tiny_skia::Color::WHITE);
        let i = (30 * 96 + 35) * 4;
        pic.data_mut()[i..i + 3].fill(0);
        let mut mask = marker::Mask::new(
            &pic,
            marker::COLORS[0],
            16.,
            marker::Style {
                transparency: t,
                ..Default::default()
            },
        );
        mask.segment(&mut pic, [10., 30.], [80., 30.], 1., 1.);
        let first = rgb(&pic, 40, 30);
        assert_eq!(
            first[2],
            ((255 * t as u32 + 22 * (100 - t as u32) + 50) / 100) as u8
        );
        blue.push(first[2]);
        mask.segment(&mut pic, [80., 30.], [10., 30.], 1., 1.);
        assert_eq!(first, rgb(&pic, 40, 30));
        assert_eq!(rgb(&pic, 35, 30), [0; 3]);
    }
    assert!(blue[0] < blue[1] && blue[1] < blue[2]);
}
#[test]
fn marker_caps_pressure_and_clipping() {
    for tip in [marker::Tip::Round, marker::Tip::Flat] {
        let mut pic = Pixmap::new(100, 64).unwrap();
        pic.fill(tiny_skia::Color::WHITE);
        let mut mask = marker::Mask::new(
            &pic,
            marker::COLORS[1],
            20.,
            marker::Style {
                tip,
                ..Default::default()
            },
        );
        mask.segment(&mut pic, [20., 20.], [80., 20.], 1., 1.);
        assert_eq!(rgb(&pic, 11, 11) == [255; 3], tip == marker::Tip::Round);
        mask.segment(&mut pic, [10., 48.], [90., 48.], 0., 1.);
        assert_eq!(rgb(&pic, 10, 55), [255; 3]);
        assert_ne!(rgb(&pic, 90, 55), [255; 3]);
        mask.segment(&mut pic, [-50., 20.], [200., 20.], 1., 1.);
        assert_ne!(rgb(&pic, 99, 20), [255; 3]);
    }
}
#[test]
fn marker_fast_path_matches_full_render_and_keeps_pen_settings() {
    for tip in [marker::Tip::Round, marker::Tip::Flat] {
        let mut a = app();
        a.action(Color(6));
        a.action(Width(4));
        a.key('m' as u32, false, false);
        a.action(Nib(tip));
        a.action(Color(3));
        a.action(Width(2));
        a.action(Transparency(75));
        a.action(More);
        a.render();
        a.damage = None;
        stroke(&mut a);
        assert!(a.status && !a.full);
        let (_, _, w, h) = a.damage.unwrap();
        assert!(w < 150 && h < 100);
        a.render_status();
        let fast = a.pix.clone();
        a.render();
        assert!(fast.data() == a.pix.data());
        assert_eq!(a.board.objects[0].color, marker::COLORS[3]);
        a.action(Use(Tool::Pen));
        stroke(&mut a);
        assert_eq!(a.board.objects[1].color, board::COLORS[6]);
        assert_eq!(a.board.objects[1].size, 15.);
    }
}
#[test]
fn marker_save_load_undo_and_erase() -> Result<()> {
    let mut a = app();
    a.key('m' as u32, false, false);
    a.action(Nib(marker::Tip::Round));
    a.action(Transparency(25));
    stroke(&mut a);
    let path = std::env::temp_dir().join(format!("highlight-{}.rdrawen", std::process::id()));
    a.board.save(&path)?;
    let b = Board::load(&path)?;
    let Mark::Highlight { points, style } = &b.objects[0].mark else {
        panic!()
    };
    assert_eq!(points.len(), 3);
    assert_eq!(style.transparency, 25);
    assert_eq!(style.tip, marker::Tip::Round);
    assert_eq!(b.used().0, 3);
    assert_eq!(b.hit([142., 101.]), Some(0));
    a.action(Use(Tool::Erase));
    a.press([190., 145.], 1, 1.);
    assert!(a.board.objects.is_empty());
    a.action(Undo);
    assert_eq!(a.board.objects.len(), 1);
    a.action(Redo);
    assert!(a.board.objects.is_empty());
    let invalid = fs::read_to_string(&path)?.replace("\"transparency\":25", "\"transparency\":110");
    fs::write(&path, invalid)?;
    assert!(Board::load(&path).is_err());
    fs::remove_file(path)?;
    Ok(())
}
#[test]
fn marker_controls_fit_small_screens() {
    let mut a = App::new(540, 336).unwrap();
    a.key('m' as u32, false, false);
    a.render();
    for (i, x) in [63., 83., 103., 123., 143.].iter().enumerate() {
        a.press([*x, 291.], 1, 1.);
        a.key(('1' as u32) + i as u32, false, false);
        stroke(&mut a);
        assert_eq!(a.board.objects[i].color, marker::COLORS[i]);
        assert_eq!(a.board.objects[i].size, marker::WIDTHS[i]);
    }
    a.press([250., 291.], 1, 1.);
    a.press([331., 291.], 1, 1.);
    stroke(&mut a);
    let Mark::Highlight { style, .. } = a.board.objects.last().unwrap().mark else {
        panic!()
    };
    assert_eq!(style.tip, marker::Tip::Round);
    assert_eq!(style.transparency, 75);
}

fn click(a: &mut App, p: [f32; 2]) {
    a.press(p, 1, 1.);
    a.release(p, 1);
}
fn type_name(a: &mut App, name: &str) {
    a.key('u' as u32, true, false);
    for c in name.chars() {
        a.key(c as u32, false, false);
    }
    a.key(0xff0d, false, false);
}
/// A frame of the full render equals what the partial updates left on screen.
fn matches_full_render(a: &mut App) {
    let partial = a.pix.clone();
    a.render();
    assert!(partial.data() == a.pix.data());
}
#[test]
fn bucket_fills_a_closed_shape_only() -> Result<()> {
    let mut a = app();
    a.action(Use(Tool::Box));
    a.press([200., 150.], 1, 1.);
    a.release([300., 250.], 1);
    a.action(Use(Tool::Fill));
    a.action(Color(5));
    a.render();
    click(&mut a, [250., 200.]);
    a.render();
    let fill = [0xe8, 0x52, 0x39];
    assert_eq!(rgb(&a.pix, 250, 200), fill);
    assert_eq!(rgb(&a.pix, 203, 153), fill);
    assert_eq!(rgb(&a.pix, 320, 201), [255; 3]);
    assert_eq!(a.board.objects.len(), 2);
    // The same colour again adds nothing.
    click(&mut a, [250., 200.]);
    assert_eq!(a.board.objects.len(), 2);
    let path = std::env::temp_dir().join(format!("fill-{}.rdrawen", std::process::id()));
    a.board.save(&path)?;
    let b = Board::load(&path)?;
    fs::remove_file(path)?;
    assert_eq!(b.objects.len(), 2);
    assert_eq!(b.hit([250. - 48., 200. - 44.]), Some(1));
    a.action(Undo);
    a.render();
    assert_eq!(rgb(&a.pix, 250, 200), [255; 3]);
    Ok(())
}
#[test]
fn shared_dialogs_save_and_open() -> Result<()> {
    let dir = std::env::temp_dir().join(format!("rdrawen-dialog-{}", std::process::id()));
    fs::create_dir(&dir)?;
    let path = dir.join("kelas.rdrawen");
    let mut a = app();
    stroke(&mut a);
    a.file = Some(dir.join("x.rdrawen"));
    a.action(SaveAs);
    type_name(&mut a, "kelas");
    assert_eq!(a.file.as_deref(), Some(path.as_path()));
    assert!(Board::load(&path)?.objects.len() == 1);
    a.action(New);
    assert!(a.board.objects.is_empty());
    a.file = Some(dir.join("x.rdrawen"));
    a.action(Open);
    type_name(&mut a, "kelas.rdrawen");
    assert_eq!(a.board.objects.len(), 1);
    // Unsaved work, then "Yes": saved before the new board replaces it.
    stroke(&mut a);
    a.action(New);
    a.key('y' as u32, false, false);
    assert!(a.board.objects.is_empty());
    assert_eq!(Board::load(&path)?.objects.len(), 2);
    fs::remove_dir_all(dir)?;
    Ok(())
}
#[test]
fn palette_and_other_colours() {
    let mut a = app();
    a.render();
    click(&mut a, [20., 450.]);
    a.key(0xff50, false, false); // first swatch: black
    a.key(0xff53, false, false);
    a.key(0xff0d, false, false);
    stroke(&mut a);
    assert_eq!(a.board.objects[0].color, 0x993300);
    a.key('c' as u32, false, false);
    a.key(0xff57, false, false); // "More colours"
    a.key(0xff0d, false, false);
    for c in "12ab34".chars() {
        a.key(c as u32, false, false);
    }
    a.key(0xff0d, false, false);
    stroke(&mut a);
    assert_eq!(a.board.objects[1].color, 0x12ab34);
}
#[test]
fn stroke_along_the_edge_stays_partial() {
    for tool in [Tool::Pen, Tool::Marker] {
        let mut a = app();
        a.action(Use(tool));
        a.action(Width(4));
        a.render();
        a.damage = None;
        a.press([60., 50.], 1, 1.);
        for p in [
            [20., 60.],
            [200., 20.],
            [799., 300.],
            [820., 460.],
            [300., 433.],
        ] {
            a.motion(p, 1.);
            assert!(!a.full);
        }
        a.release([300., 433.], 1);
        a.render_status();
        matches_full_render(&mut a);
    }
}
/// Copies what would be sent to the X server onto `screen`.
fn send_to(screen: &mut Pixmap, a: &mut App) {
    a.compose();
    let mut areas: Vec<_> = a.damage.take().into_iter().collect();
    areas.append(&mut a.strips);
    if a.status {
        areas.extend(a.render_status());
    }
    let stride = screen.width() as usize * 4;
    for (x, y, w, h) in areas {
        for row in y..y + h {
            let at = row as usize * stride + x as usize * 4;
            screen.data_mut()[at..at + w as usize * 4]
                .copy_from_slice(&a.pix.data()[at..at + w as usize * 4]);
        }
    }
}
#[test]
fn dragging_sends_only_the_outline() {
    let mut a = app();
    stroke(&mut a);
    for tool in [Tool::Line, Tool::Arrow, Tool::Box, Tool::Oval, Tool::Pick] {
        a.action(Use(tool));
        a.action(Width(4));
        a.render();
        a.damage = None;
        let mut screen = a.pix.clone();
        let from = if tool == Tool::Pick {
            [150., 130.]
        } else {
            [100., 80.]
        };
        a.press(from, 1, 1.);
        if a.full {
            a.render();
        }
        send_to(&mut screen, &mut a);
        for to in [[700., 400.], [60., 440.], [790., 50.], [600., 380.]] {
            a.motion(to, 1.);
            a.compose();
            assert!(!a.full);
            let sent: i32 = a.strips.iter().map(|r| r.2 * r.3).sum();
            if tool != Tool::Pick {
                assert!(sent < 752 * 390 / 2, "{tool:?} sends {sent} pixels");
            }
            send_to(&mut screen, &mut a);
            let bad: Vec<_> = (0..screen.data().len() / 4)
                .filter(|i| screen.data()[i * 4..i * 4 + 4] != a.pix.data()[i * 4..i * 4 + 4])
                .map(|i| (i % 800, i / 800))
                .collect();
            assert!(
                bad.is_empty(),
                "{tool:?} {to:?} {} {:?}",
                bad.len(),
                &bad[..bad.len().min(6)]
            );
        }
        a.release([600., 380.], 1);
        if tool != Tool::Pick {
            assert!(!a.full, "a new shape needs no second drawing");
        }
        if a.full {
            a.render();
        }
        send_to(&mut screen, &mut a);
        a.render();
        assert!(screen.data() == a.pix.data(), "{tool:?}");
    }
}
#[test]
fn held_eraser_removes_along_its_path_and_undoes_at_once() {
    for button in [1, 3] {
        let mut a = app();
        for x in [200., 300., 400.] {
            a.action(Use(Tool::Line));
            a.press([x, 100.], 1, 1.);
            a.release([x, 300.], 1);
        }
        a.action(Use(if button == 1 { Tool::Erase } else { Tool::Pen }));
        a.render();
        a.press([150., 200.], button, 1.);
        // One long jump must not skip what lies between.
        a.motion([350., 200.], 1.);
        assert_eq!(a.board.objects.len(), 1);
        a.release([450., 200.], button);
        assert!(a.board.objects.is_empty());
        a.motion([500., 200.], 1.);
        a.action(Undo);
        assert_eq!(a.board.objects.len(), 3);
    }
}
#[test]
fn double_click_changes_a_swatch_and_keeps_it() -> Result<()> {
    let dir = std::env::temp_dir().join(format!("rdrawen-swatch-{}", std::process::id()));
    let file = dir.join("palet.json");
    let mut a = app();
    a.use_swatches(file.clone());
    a.render();
    // The second swatch of the pen, clicked once only selects it.
    click(&mut a, [95., 456.]);
    stroke(&mut a);
    assert_eq!(a.board.objects[0].color, board::COLORS[1]);
    click(&mut a, [95., 456.]);
    click(&mut a, [95., 456.]);
    for c in "12ab34".chars() {
        a.key(c as u32, false, false);
    }
    a.key(0xff0d, false, false);
    stroke(&mut a);
    assert_eq!(a.board.objects[1].color, 0x12ab34);
    let mut b = app();
    b.use_swatches(file);
    b.action(Color(1));
    stroke(&mut b);
    assert_eq!(b.board.objects[0].color, 0x12ab34);
    b.action(Use(Tool::Marker));
    b.action(Color(1));
    stroke(&mut b);
    assert_eq!(b.board.objects[1].color, marker::COLORS[1]);
    fs::remove_dir_all(dir)?;
    Ok(())
}
#[test]
fn saving_two_files_at_once() {
    let dir = std::env::temp_dir().join(format!("rdrawen-atomic-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let writers: Vec<_> = ["a", "b"]
        .map(|name| {
            let path = dir.join(name);
            std::thread::spawn(move || {
                for _ in 0..100 {
                    board::atomic(&path, b"papan").unwrap();
                }
            })
        })
        .into_iter()
        .collect();
    assert!(writers.into_iter().all(|t| t.join().is_ok()));
    fs::remove_dir_all(dir).unwrap();
}
/// After `step` the screen matches a full drawing, without the board being drawn again.
fn partial(a: &mut App, screen: &mut Pixmap, what: &str, step: impl FnOnce(&mut App)) {
    step(a);
    assert!(!a.full, "{what} draws the whole board");
    send_to(screen, a);
    let mut fresh = app();
    std::mem::swap(&mut fresh.pix, &mut a.pix);
    a.pix = fresh.pix.clone();
    a.render();
    assert!(
        screen.data() == a.pix.data(),
        "{what} leaves the screen wrong"
    );
    a.damage = None;
}
#[test]
fn tools_colours_and_dialogs_do_not_redraw_the_board() {
    let mut a = app();
    stroke(&mut a);
    a.render();
    a.damage = None;
    let mut screen = a.pix.clone();
    let s = &mut screen;
    let k = |c: char| move |a: &mut App| a.key(c as u32, false, false);
    partial(&mut a, s, "eraser", k('e'));
    partial(&mut a, s, "marker", k('m'));
    partial(&mut a, s, "marker colour", |a| a.action(Color(2)));
    partial(&mut a, s, "marker width", k('4'));
    partial(&mut a, s, "transparency", |a| a.action(Transparency(75)));
    partial(&mut a, s, "pen", k('p'));
    partial(&mut a, s, "swatch", |a| click(a, [95., 456.]));
    partial(&mut a, s, "width", k('5'));
    partial(&mut a, s, "palette", k('c'));
    partial(&mut a, s, "palette hover", |a| a.motion([60., 330.], 1.));
    partial(&mut a, s, "palette closed", |a| a.key(0xff1b, false, false));
    partial(&mut a, s, "palette again", k('c'));
    partial(&mut a, s, "more colours", |a| {
        a.key(0xff57, false, false);
        a.key(0xff0d, false, false);
    });
    partial(&mut a, s, "chosen colour", |a| a.key(0xff0d, false, false));
    partial(&mut a, s, "save as", |a| a.action(SaveAs));
    partial(&mut a, s, "dialog closed", |a| a.key(0xff1b, false, false));
    partial(&mut a, s, "unsaved question", |a| a.action(New));
    partial(&mut a, s, "question closed", |a| {
        a.key(0xff1b, false, false)
    });
    partial(&mut a, s, "swatch dialog", |a| {
        click(a, [95., 456.]);
        click(a, [95., 456.]);
    });
    partial(&mut a, s, "swatch changed", |a| {
        for c in "445566".chars() {
            a.key(c as u32, false, false);
        }
        a.key(0xff0d, false, false);
    });
}
#[test]
fn bucket_paints_the_window_without_drawing_the_board_again() {
    let mut a = app();
    a.action(Use(Tool::Oval));
    a.press([200., 120.], 1, 1.);
    a.release([420., 300.], 1);
    stroke(&mut a);
    a.action(Use(Tool::Fill));
    a.render();
    a.damage = None;
    let mut screen = a.pix.clone();
    // Inside the ellipse, outside it, and over a fill again in another colour.
    for (p, color) in [([310., 210.], 5), ([600., 100.], 7), ([310., 210.], 9)] {
        a.action(Color(color));
        send_to(&mut screen, &mut a);
        let count = a.board.objects.len();
        click(&mut a, p);
        assert!(!a.full);
        assert_eq!(a.board.objects.len(), count + 1);
        send_to(&mut screen, &mut a);
        a.render();
        assert!(screen.data() == a.pix.data());
        a.damage = None;
    }
    // No grid dot is left as a hole in the filled background.
    for y in 50..420 {
        for x in 500..790 {
            assert_eq!(rgb(&a.pix, x, y), [0xff, 0xc3, 0x35]);
        }
    }
}
