//! Close / Previous / Next / ZoomIn / ZoomOut (`L/lightbox-close.tsx`, `-previous`, `-next`, `-zoom-in`,
//! `-zoom-out`): buttons emitting `Action`s with `Activation` (keyboard vs pointer, UI-111), disabled state from
//! `ControlsView`, no-pull region (registered control rect), `ButtonState` for styling.
//!
//! Spec: UI-306, 307, 400…402, UI-111. Owner: **B-CHROME**. Keys: `keys::control(ControlId::…)`.

use ramka_core::ControlId;
use rune::{Cx, El};

use crate::ctx::Lb;

/// Styling state of a library button.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ButtonState {
    pub disabled: bool,
    pub pressed: bool,
    pub hovered: bool,
    pub focus_visible: bool,
}

pub struct Button<'a, S: 'static> {
    pub(crate) lb: &'a Lb<'a, S>,
    pub(crate) control: ControlId,
    pub(crate) label: Option<String>,
    pub(crate) children: Vec<El>,
    pub(crate) style: Option<super::StyleFn<'a, ButtonState>>,
}

fn button<'a, S: 'static>(lb: &'a Lb<'a, S>, control: ControlId) -> Button<'a, S> {
    Button {
        lb,
        control,
        label: None,
        children: Vec::new(),
        style: None,
    }
}

pub fn close<'a, S: 'static>(lb: &'a Lb<'a, S>) -> Button<'a, S> {
    button(lb, ControlId::Close)
}
pub fn previous<'a, S: 'static>(lb: &'a Lb<'a, S>) -> Button<'a, S> {
    button(lb, ControlId::Previous)
}
pub fn next<'a, S: 'static>(lb: &'a Lb<'a, S>) -> Button<'a, S> {
    button(lb, ControlId::Next)
}
pub fn zoom_in<'a, S: 'static>(lb: &'a Lb<'a, S>) -> Button<'a, S> {
    button(lb, ControlId::ZoomIn)
}
pub fn zoom_out<'a, S: 'static>(lb: &'a Lb<'a, S>) -> Button<'a, S> {
    button(lb, ControlId::ZoomOut)
}

impl<'a, S: 'static> Button<'a, S> {
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }
    pub fn child(mut self, el: El) -> Self {
        self.children.push(el);
        self
    }
    /// Restyle from state (hover/press/focus/disabled visuals belong to the skin).
    pub fn style(mut self, f: impl Fn(El, &ButtonState) -> El + 'a) -> Self {
        self.style = Some(Box::new(f));
        self
    }
    pub fn build(self, cx: &mut Cx<S>) -> El {
        let _ = (cx, self.lb, self.control);
        todo!("B-CHROME")
    }
}

#[cfg(test)]
mod tests {
    #[allow(unused_imports)]
    use super::*;

    #[test]
    #[ignore = "W0 stub: B-CHROME replaces this with real tests (use LightboxState::for_test + rune::Runtime)"]
    fn placeholder() {}
}
