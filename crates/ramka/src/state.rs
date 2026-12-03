//! `LightboxState`: the app-owned state (one per lightbox) that owns the core and the Live channels.
//!
//! W0 wrote the shell (`new`, `view`, `for_test`, `is_mounted`, pass registry storage); ownership passes to
//! **I-BIND**, which implements `poll` (input-before-rAF rule, PLAN §3.2), Live publishing (`Live::snap`),
//! pass-registry sync, effects (`tx.focus` / `tx.scroll_to_instant` / haptics), the event queue and the
//! environment, and may add private fields.
//!
//! Time: `poll` receives the Rune frame clock in **seconds** (`AppSpec::poll`'s `now`); core gets
//! `now_ms = now_s * 1000.0`.

use std::cell::RefCell;

use ramka_core::{Action, LightboxConfig, LightboxCore, LightboxEvent, ViewState};

use crate::ctx::PassRegistry;
use crate::handle::Handle;

pub struct LightboxState {
    pub(crate) cfg: LightboxConfig,
    /// `None` in `for_test` and until I-BIND constructs the core (lazily on first `poll` or in `new`).
    pub(crate) core: Option<LightboxCore>,
    /// View used when there is no core (tests / before the first poll).
    pub(crate) fallback_view: ViewState,
    /// Registry being filled by the current build pass.
    pub(crate) pass: RefCell<PassRegistry>,
    /// Last finished build pass.
    pub(crate) published: RefCell<PassRegistry>,
    /// Actions queued by handlers that ran without a core (forwarded on the next poll).
    #[allow(dead_code)] // I-BIND
    pub(crate) pending_actions: Vec<Action>,
    pub(crate) events: Vec<LightboxEvent>,
}

impl LightboxState {
    /// A closed lightbox with `cfg`. Cheap; does not touch Rune.
    pub fn new(cfg: LightboxConfig) -> Self {
        LightboxState {
            cfg,
            core: None,
            fallback_view: ViewState::default(),
            pass: RefCell::new(PassRegistry::default()),
            published: RefCell::new(PassRegistry::default()),
            pending_actions: Vec::new(),
            events: Vec::new(),
        }
    }

    pub fn config(&self) -> &LightboxConfig {
        &self.cfg
    }

    pub fn set_config(&mut self, cfg: LightboxConfig) {
        self.cfg = cfg;
    }

    /// Forward from `AppSpec::poll` (`now_s` = frame clock seconds). True only when something the view
    /// structure reads changed. **I-BIND implements**; until then a core-less state is inert.
    pub fn poll(&mut self, now_s: f64, tx: &mut rune::Tx) -> bool {
        let _ = (now_s, tx);
        if self.core.is_none() {
            return false;
        }
        todo!("I-BIND")
    }

    /// The last published view state.
    pub fn view(&self) -> &ViewState {
        match &self.core {
            Some(core) => core.view(),
            None => &self.fallback_view,
        }
    }

    /// Content present (open or animating closed): mount the Layer part iff true.
    pub fn is_mounted(&self) -> bool {
        self.view().mounted
    }

    /// Imperative handle (UI-802).
    pub fn handle(&mut self) -> Handle<'_> {
        Handle { st: self }
    }

    /// Drain consumer callbacks (`onOpenChange`, `onValueChange`, …) as data.
    pub fn take_events(&mut self) -> Vec<LightboxEvent> {
        std::mem::take(&mut self.events)
    }

    /// Parts tests without a core: render from a fixed `ViewState`.
    #[doc(hidden)]
    pub fn for_test(view: ViewState) -> Self {
        let mut s = LightboxState::new(LightboxConfig::default());
        s.fallback_view = view;
        s
    }

    /// The published pass registry (tests and I-BIND).
    #[doc(hidden)]
    pub fn published_pass(&self) -> std::cell::Ref<'_, PassRegistry> {
        self.published.borrow()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shell_defaults_closed() {
        let s = LightboxState::new(LightboxConfig::default());
        assert!(!s.is_mounted());
        assert_eq!(s.view(), &ViewState::default());
    }

    #[test]
    fn for_test_renders_given_view() {
        let v = ViewState {
            mounted: true,
            open: true,
            item_count: 3,
            ..ViewState::default()
        };
        let s = LightboxState::for_test(v.clone());
        assert!(s.is_mounted());
        assert_eq!(s.view(), &v);
    }
}
