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
    assert!(!a.full && a.chrome);
    let (_, _, w, h) = a.damage.unwrap();
    assert!(w < 110 && h < 70);
    a.render_chrome();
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
    a.action(Accept);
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
        assert!(a.chrome && !a.full);
        let (_, _, w, h) = a.damage.unwrap();
        assert!(w < 150 && h < 100);
        a.render_chrome();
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
