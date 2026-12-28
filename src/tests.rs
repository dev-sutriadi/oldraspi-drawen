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
