//! Demo app wiring (PLAN §4.8): state, `init`, `view`, `poll`, image setup, `App` options.
//! **Implemented by W0; frozen.** Behaviour lives in the D-* modules this file calls.

use ramka::{Lb, LightboxState};
use rune::{Cx, El, Image, ImageCache, Tx, Waker};

use std::time::Duration;

use crate::fixtures::{self, Fixture, FixtureKind};
use crate::gallery::skin::{Prefs, Skin};
use crate::photos::PHOTOS;

/// Loaded image handles (kept in state; never load in `view`, RUNE-NOTES §5.2). Index = `PHOTOS` index.
#[derive(Default)]
pub struct Images {
    pub cache: Option<ImageCache>,
    /// Full-resolution rasters (viewer media + trigger tiles).
    pub photos: Vec<Image>,
    /// PLH-010/011 acceptance hook (AT-L16): `(index, lightbox ms)` — the item's destination image is
    /// treated as still loading (the viewer draws no media image) while its trigger thumbnail stays
    /// available, until the lightbox clock reaches `at`. `None` in the pages and the other suites.
    pub pending_destination: Option<(usize, f64)>,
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
    s.lb.set_waker(waker.clone());
    crate::trace::set_waker(waker.clone());
    let cache = ImageCache::new(waker);
    s.images.photos = PHOTOS
        .iter()
        .map(|p| cache.file(asset(p.file), 0.0, 2.0))
        .collect();
    // Headless capture lanes (`--snap`, `--tree`, `--out`) run on a virtual clock that does not wait for the
    // background decoders: decode up front so captures are deterministic.
    #[cfg(not(target_arch = "wasm32"))]
    if std::env::args().any(|a| matches!(a.as_str(), "--snap" | "--tree" | "--out" | "--video")) {
        for image in &s.images.photos {
            let _ = image.wait();
        }
    }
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
    // UI-710: a layout toggle's View Transition — captured in the first lightbox frame after the click, the
    // update (layout flip, crossfade start) runs at the next one.
    if s.lb.framed_now()
        && let Some((ghost, captured)) = s.skin.pending_layout.take()
    {
        if captured {
            let reduced = s.lb.published_pass().env.reduced_motion;
            s.skin
                .toggle_layout(&mut s.prefs, reduced, ghost, s.lb.now_ms(), tx);
        } else {
            s.skin.pending_layout = Some((ghost, true));
        }
        tx.wake_after(Duration::ZERO);
    }
    // The skin steps on the lightbox's frame time (web: the frame's rAF time, not Rune's poll time).
    let skin = s.skin.poll(s.lb.now_ms() / 1000.0, &s.lb, tx);
    crate::trace::on_poll(s, now, tx);
    // AT-L16: the pending destination image "decodes" at its deadline (the real media would fire
    // `load`); the view rebuild then registers the decoded image with the core.
    let decoded = if let Some((_, at)) = s.images.pending_destination
        && now * 1000.0 >= at
    {
        s.images.pending_destination = None;
        tx.wake_after(Duration::ZERO);
        true
    } else {
        false
    };
    skin || lb || decoded
}

/// `AppSpec::on_key`: physical Control reaches only the app hook (SPIKES S8, ICR W0-SPIKES-2, GES-630).
pub fn on_key(s: &mut DemoApp, e: &rune::KeyEvent, tx: &mut Tx) -> bool {
    s.lb.on_app_key(e, tx)
}

/// Headless snapshot scenes (`--scene NAME` with `--snap`) for input `--script` cannot express. `pull`: open
/// tile 0 at 3.0 s (after the captures' image uploads settle), then a touch pull straight down from
/// (x 640, y 330) starting at 4.6 s, 8 px every 15 ms until 4.9 s (+160 px), released at 5.5 s.
fn scene_pull(s: &mut DemoApp) {
    use ramka::ScriptStep;
    use ramka::core::{Action, Activation, PointerPhase, TriggerId};
    let mut steps = vec![(
        3000.0,
        ScriptStep::Action(Action::ActivateTrigger {
            trigger: TriggerId(0),
            how: Activation::Pointer,
        }),
    )];
    let finger = |t: f64, phase, x: f64, y: f64| (t, ScriptStep::Finger { phase, x, y });
    steps.push(finger(4600.0, PointerPhase::Down, 640.0, 330.0));
    for i in 1..=20 {
        steps.push(finger(
            4600.0 + 15.0 * f64::from(i),
            PointerPhase::Move,
            640.0,
            330.0 + 8.0 * f64::from(i),
        ));
    }
    steps.push(finger(5500.0, PointerPhase::Up, 640.0, 490.0));
    s.lb.queue_script(steps);
}

/// A named `--scene` setup.
pub type Scene = (&'static str, fn(&mut DemoApp));

/// The scenes available to `--scene`.
pub const SCENES: &[Scene] = &[("pull", scene_pull)];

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
        scenes: SCENES,
        ..rune::AppSpec::new("ramka", (1100.0, 760.0), init_fn, view)
    };
    rune::App::new(spec)
        .tab_visits_controls(true)
        .modifier_keys()
        // `<body class="… antialiased">` (apps/docs/app/layout.tsx): macOS Chrome draws the page's text without
        // font smoothing's outline dilation, which is Rune's `Off`.
        .font_smoothing(rune::FontSmoothing::Off)
        .compositor(crate::glass::GlassCompositor::default())
        .run();
}
