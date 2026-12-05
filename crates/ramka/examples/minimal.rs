//! The smallest ramka lightbox: three tiles that open a carousel with ramka's morph, swipe/wheel/keyboard
//! navigation, zoom, pull-to-close and a Close button. `cargo run -p ramka --example minimal`
//!
//! The README's "Use the library" section shows this file up to its tests, verbatim (the `readme` test checks).
use ramka::core::{ItemId, LightboxConfig, RootConfig, Size, TriggerId};
use ramka::{Lb, LightboxState, parts};
use rune::{Color, Cx, El, Pixels, Tx, Waker};

const PHOTOS: usize = 3;

struct App {
    lb: LightboxState,
    photos: Vec<Pixels>,
}

fn id(i: usize) -> ItemId {
    ItemId::from(format!("photo-{i}"))
}

fn init() -> App {
    let cfg = LightboxConfig {
        root: RootConfig {
            item_ids: Some((0..PHOTOS).map(id).collect()),
            ..RootConfig::default()
        },
        ..LightboxConfig::default()
    };
    // Solid 4 × 3 placeholders; a real app loads images (e.g. `rune::ImageCache`).
    let photos = (0..PHOTOS)
        .map(|i| {
            let p = Pixels::new();
            p.set(4, 3, [80 * i as u8, 120, 200, 255].repeat(12));
            p
        })
        .collect();
    App {
        lb: LightboxState::new(cfg),
        photos,
    }
}

fn setup(s: &mut App, waker: Waker) {
    s.lb.set_waker(waker);
}

fn poll(s: &mut App, now: f64, tx: &mut Tx) -> bool {
    s.lb.poll(now, tx)
}

fn view(s: &App, cx: &mut Cx<App>) -> El {
    let lb = Lb::begin(&s.lb, |s: &mut App| &mut s.lb, cx);
    let mut tiles = rune::row().gap(8.0).pl(24.0).pt(24.0);
    for (i, photo) in s.photos.iter().enumerate() {
        tiles = tiles.child(
            parts::trigger(&lb, TriggerId(i as u64), id(i))
                .image(photo, Size::new(400.0, 300.0))
                .label(format!("Photo {}", i + 1))
                .build(cx)
                .size(160.0, 120.0),
        );
    }
    let mut root = rune::col().key("root").w_full().h_full().child(tiles);
    // The overlay exists only while the lightbox is mounted (open, or closing).
    if s.lb.is_mounted() {
        let slides = parts::slides(&lb)
            .slide(|i, _| {
                let media = parts::media(&lb, i).size(400.0, 300.0).image(&s.photos[i]);
                let zoom = parts::zoom(&lb, i).child(media.el());
                let item = parts::item(&lb, i).child(zoom.el());
                parts::slide(&lb, i).child(item.el()).el()
            })
            .build(cx)
            .absolute(0.0, 0.0)
            .w_full()
            .h_full();
        let close = parts::close(&lb)
            .child(rune::text("Close").color(Color::WHITE))
            .build(cx)
            .absolute(16.0, 16.0);
        let content = parts::content(&lb)
            .label("Photos")
            .child(slides)
            .child(close)
            .build(cx);
        let backdrop = parts::backdrop(&lb).fill(Color::BLACK).build(cx);
        root = root.child(parts::layer(&lb).child(backdrop).child(content).build(cx));
    }
    lb.finish(cx);
    root
}

fn main() {
    let spec = rune::AppSpec {
        setup: Some(setup),
        poll: Some(poll),
        ..rune::AppSpec::new("ramka minimal", (900.0, 600.0), init, view)
    };
    rune::App::new(spec).run();
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The README example works: a click on the first tile opens the lightbox on it, Escape closes it.
    #[test]
    fn a_click_on_a_tile_opens_the_lightbox() {
        let mut rt = rune::Runtime::new(init(), view, (900.0, 600.0), rune::Env::new(false, 2.0));
        rt.poll = Some(poll);
        rt.check_live_only(false);
        let run = |rt: &mut rune::Runtime<App>, frames: usize| {
            for _ in 0..frames {
                rt.frame(1.0 / 60.0);
            }
        };
        run(&mut rt, 3);
        let (r, _) = rt
            .presented(&ramka::keys::trigger(TriggerId(0)))
            .expect("tile 0 on screen");
        let (x, y) = (r[0] + r[2] / 2.0, r[1] + r[3] / 2.0);
        rt.pointer_move(x, y);
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        run(&mut rt, 60);
        let v = rt.state.lb.view();
        assert!(v.open && v.mounted, "open after the click");
        assert_eq!(v.active_index, 0);
        let esc = rune::KeyEvent {
            key: rune::Key::Escape,
            mods: rune::Mods::default(),
        };
        rt.key(esc.clone());
        rt.key_up(esc);
        run(&mut rt, 60);
        assert!(!rt.state.lb.view().mounted, "closed after Escape");
    }
}

#[cfg(test)]
mod readme {
    /// The README's "Use the library" block is this file (up to the tests), so it is compiled with it.
    #[test]
    fn the_readme_shows_this_example() {
        let src = include_str!("minimal.rs");
        let code = &src[..src.find("#[cfg(test)]").expect("tests")];
        let readme = include_str!("../../../README.md");
        assert!(
            readme.contains(code.trim_end()),
            "README.md must contain crates/ramka/examples/minimal.rs verbatim (up to its tests)"
        );
    }
}
