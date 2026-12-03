//! Demo skin state (UI-607, 608, 616, 621…624, 701, 710): every [DEMO] state-driven transition through
//! `ramka::core::css` (chrome hide recipe 200 ms ease + visibility delay, zoomed/pull chrome rules, snug
//! neighbour dimming, backdrop `1 − 0.6·pull`), the Content/Backdrop 360 ms fades declared to core as
//! `SkinTransitions`, strip fade-in when positioned, and the layout toggle (persisted under
//! `ramka-docs-slides-layout`: prefs file natively / `localStorage` on web; 250 ms full-viewport crossfade).
//! Owner: **D-SKIN**. Time: `poll`'s `now` is seconds; `css` wants ms.

use ramka::LightboxState;
use ramka::core::css::SkinTransitions;
use rune::Tx;

use crate::fixtures::Fixture;

/// Slides layout (UI-616).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SlidesLayout {
    #[default]
    Snug,
    Bleed,
}

/// Persisted demo preferences.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Prefs {
    pub slides_layout: SlidesLayout,
}

impl Prefs {
    /// Read once at mount; storage failures ⇒ defaults. W0 stub: defaults.
    pub fn load() -> Self {
        Prefs::default()
    }
    /// Persist (failures ignored).
    pub fn save(&self) {}
}

/// Skin transition state (fields owned by D-SKIN).
#[derive(Clone, Debug, Default)]
pub struct Skin {
    _owned_by_d_skin: (),
}

impl Skin {
    pub fn new(fixture: &Fixture, prefs: &Prefs) -> Self {
        let _ = (fixture, prefs);
        Skin::default()
    }
    /// Advance skin transitions from the lightbox view; true when the view must rebuild. W0 stub: inert.
    pub fn poll(&mut self, now_s: f64, lb: &LightboxState, tx: &mut Tx) -> bool {
        let _ = (now_s, lb, tx);
        false
    }
}

/// Content/Backdrop fades declared to core (UI-607/608): 360 ms `ROOT_FADE` from 0, backdrop `1 − 0.6·pull`.
pub fn skin_transitions() -> SkinTransitions {
    todo!("D-SKIN")
}

#[cfg(test)]
mod tests {
    #[allow(unused_imports)]
    use super::*;

    #[test]
    #[ignore = "W0 stub: D-SKIN replaces this with real tests"]
    fn placeholder() {}
}
