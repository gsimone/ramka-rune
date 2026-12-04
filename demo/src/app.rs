//! Demo app wiring (PLAN §4.8): state, `init`, `view`, `poll`, image setup, `App` options.
//! **Implemented by W0; frozen.** Behaviour lives in the D-* modules this file calls.

use ramka::{Lb, LightboxState};
use rune::{Cx, El, Image, ImageCache, Tx, Waker};

use crate::fixtures::{self, Fixture, FixtureKind};
use crate::gallery::skin::{Prefs, Skin};
use crate::photos::PHOTOS;

/// Loaded image handles (kept in state; never load in `view`, RUNE-NOTES §5.2). Index = `PHOTOS` index.
#[derive(Default)]
pub struct Images {
    pub cache: Option<ImageCache>,
    /// Full-resolution rasters (viewer media + trigger tiles).
    pub photos: Vec<Image>,
}

/// The demo's app state `S`.
pub struct DemoApp {
    pub lb: LightboxState,
    pub fixture: Fixture,
    pub images: Images,
    pub skin: Skin,
    pub prefs: Prefs,
}

/// Build the state for a fixture. No `ImageCache` needed (headless tests run without images).
pub fn init(kind: FixtureKind) -> DemoApp {
    let fixture = fixtures::fixture(kind);
    let prefs = Prefs::load();
    let lb = LightboxState::new(fixture.config.clone());
    let skin = Skin::new(&fixture, &prefs);
    DemoApp {
        lb,
        fixture,
        images: Images::default(),
        skin,
        prefs,
    }
}

fn init_home() -> DemoApp {
    init(FixtureKind::Home)
}

/// Load every photo through an `ImageCache` (native: `demo/assets/`; web: page-relative `assets/`).
pub fn setup(s: &mut DemoApp, waker: Waker) {
    let cache = ImageCache::new(waker);
    s.images.photos = PHOTOS
        .iter()
        .map(|p| cache.file(asset(p.file), 0.0, 2.0))
        .collect();
    s.images.cache = Some(cache);
}

#[cfg(target_arch = "wasm32")]
fn asset(file: &str) -> String {
    format!("assets/{file}")
}

#[cfg(not(target_arch = "wasm32"))]
fn asset(file: &str) -> String {
    format!("{}/assets/{file}", env!("CARGO_MANIFEST_DIR"))
}

/// Root view: unpadded window-sized `root` ⊃ page, then the lightbox layer (last child, RUNE-NOTES §4.1).
pub fn view(s: &DemoApp, cx: &mut Cx<DemoApp>) -> El {
    let lb = Lb::begin(&s.lb, |s: &mut DemoApp| &mut s.lb, cx);
    let page = crate::page::page(s, &lb, cx);
    let mut root = rune::col().key("root").w_full().h_full().child(page);
    if s.lb.is_mounted() {
        root = root.child(crate::gallery::gallery(s, &lb, cx));
    }
    lb.finish(cx);
    root
}

/// `AppSpec::poll`: the lightbox, then the skin transitions that read its view (`now` = frame clock seconds;
/// ICR D-SKIN-4: the skin must see this frame's published view).
pub fn poll(s: &mut DemoApp, now: f64, tx: &mut Tx) -> bool {
    let lb = s.lb.poll(now, tx);
    let skin = s.skin.poll(now, &s.lb, tx);
    skin || lb
}

/// `AppSpec::on_key`: physical Control reaches only the app hook (SPIKES S8, ICR W0-SPIKES-2, GES-630).
pub fn on_key(s: &mut DemoApp, e: &rune::KeyEvent, tx: &mut Tx) -> bool {
    s.lb.on_app_key(e, tx)
}

/// Run the demo window for `kind` (native) / mount the canvas (web).
pub fn run(kind: FixtureKind) {
    let init_fn: fn() -> DemoApp = match kind {
        FixtureKind::Home => init_home,
        _ => init_home,
    };
    let spec = rune::AppSpec {
        setup: Some(setup),
        poll: Some(poll),
        on_key: Some(on_key),
        ..rune::AppSpec::new("ramka", (1100.0, 760.0), init_fn, view)
    };
    rune::App::new(spec)
        .tab_visits_controls(true)
        .modifier_keys()
        .run();
}
