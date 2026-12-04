//! Caption part (`L/lightbox-caption.tsx`): the active item's registered caption, a polite live region
//! that stays in the tree when empty, with consumer content as the pre-registration fallback.
//!
//! Spec: UI-306, UI-451, UI-452. Owner: **B-CHROME**. Key: `keys::caption()`.
//!
//! # Fallback rule (UI-451, `L/lightbox-caption.tsx:52-89`)
//!
//! `content = caption ?? (registryEmpty ? fallback : undefined)`; `hasCaption = content != null`.
//! The registry holds one entry per item whose `caption` prop is defined (`L/lightbox-item.tsx:468-472`,
//! `L/lightbox-root.tsx:631-636`), so "registry empty" means *no item anywhere registered a caption* —
//! not "the active item has none". The fallback describes one specific item and must not outlive it.
//!
//! The registry state is `ViewState::captions_registered` (ICR B-CHROME-1), filled by the core from the
//! `ItemSpec.caption`s the Item parts register. That also reproduces ramka's timing: item captions land in
//! effects after the first client paint, so the first frames of an open lightbox show the fallback and the
//! registry wins from the frame after an item with a caption registered.
//!
//! The part element is the text element itself (empty when there is no caption), so the skin can set
//! size, colour and single-line truncation through `.style(…)` (UI-618, UI-709, AT-C04);
//! `role("status")` makes it the polite live region of UI-306.

use ramka_core::ViewState;
use rune::{Cx, El};

use crate::ctx::Lb;
use crate::keys;

pub struct Caption<'a, S: 'static> {
    pub(crate) lb: &'a Lb<'a, S>,
    pub(crate) fallback: Option<String>,
    pub(crate) style: Option<Box<dyn Fn(El) -> El + 'a>>,
}

pub fn caption<'a, S: 'static>(lb: &'a Lb<'a, S>) -> Caption<'a, S> {
    Caption {
        lb,
        fallback: None,
        style: None,
    }
}

/// `content = caption ?? (registryEmpty ? fallback : undefined)` (`L/lightbox-caption.tsx:69`).
/// `Some` is `hasCaption` (a non-null content); `None` renders the empty live region.
fn resolve_caption(
    caption: Option<&str>,
    registry_empty: bool,
    fallback: Option<&str>,
) -> Option<String> {
    match caption {
        Some(text) => Some(text.to_owned()),
        None if registry_empty => fallback.map(str::to_owned),
        None => None,
    }
}

impl<'a, S: 'static> Caption<'a, S> {
    pub fn fallback(mut self, text: impl Into<String>) -> Self {
        self.fallback = Some(text.into());
        self
    }
    pub fn style(mut self, f: impl Fn(El) -> El + 'a) -> Self {
        self.style = Some(Box::new(f));
        self
    }
    pub fn build(self, cx: &mut Cx<S>) -> El {
        let Caption {
            lb,
            fallback,
            style,
        } = self;
        let view: &ViewState = lb.view();
        // `captionsRef.current.size === 0` (L/lightbox-caption.tsx:64-68, ICR B-CHROME-1).
        let registry_empty = !view.captions_registered;
        // `hasCaption` = `content` is non-null; an empty content means the empty live region.
        let content = resolve_caption(view.caption.as_deref(), registry_empty, fallback.as_deref());
        let mut e = rune::text(content.unwrap_or_default())
            .key(keys::caption())
            .role("status");
        if let Some(f) = style {
            e = f(e);
        }
        let _ = cx;
        e
    }
}

#[cfg(test)]
mod tests {
    use std::rc::Rc;

    use ramka_core::ViewState;
    use rune::{Cx, El, Env, Runtime, el};

    use crate::ctx::Lb;
    use crate::state::LightboxState;

    struct App {
        lb: LightboxState,
    }

    /// `registered` = some Item registered a caption (`ViewState::captions_registered`, which the core
    /// derives from the Item parts' `ItemSpec.caption`s).
    fn open_view(caption: Option<&'static str>, item_count: usize, registered: bool) -> ViewState {
        ViewState {
            mounted: true,
            open: true,
            item_count,
            counter: (1, item_count),
            caption: caption.map(Rc::from),
            captions_registered: registered,
            ..ViewState::default()
        }
    }

    fn view(s: &App, cx: &mut Cx<App>) -> El {
        let lb = Lb::begin(&s.lb, |s: &mut App| &mut s.lb, cx);
        let e = super::caption(&lb).fallback("X").build(cx);
        lb.finish(cx);
        el().key("root").size(400.0, 40.0).child(e)
    }

    fn rt_with(view_state: ViewState) -> Runtime<App> {
        let mut rt = Runtime::new(
            App {
                lb: LightboxState::for_test(view_state),
            },
            view,
            (400.0, 40.0),
            Env::new(false, 1.0),
        );
        rt.check_live_only(false);
        rt.frame(0.0);
        rt
    }

    fn info(rt: &Runtime<App>) -> rune::ElementInfo {
        rt.elements()
            .into_iter()
            .find(|e| e.key.as_deref() == Some("ramka/caption"))
            .expect("caption element")
    }

    fn text(rt: &Runtime<App>) -> String {
        info(rt).text.unwrap_or_default()
    }

    /// The accessibility tree's compact JSON around the caption node.
    fn a11y_node(rt: &Runtime<App>) -> String {
        let json = rt.accessibility_json().to_string();
        let needle = "\"key\":\"ramka/caption\"";
        let at = json
            .find(needle)
            .unwrap_or_else(|| panic!("caption missing from the a11y tree: {json}"));
        let start = json[..at].rfind('{').expect("node object start");
        let mut end = (start + 200).min(json.len());
        while !json.is_char_boundary(end) {
            end -= 1;
        }
        json[start..end].to_owned()
    }

    #[test]
    fn shows_the_active_items_registered_caption() {
        // UI-451 / AT-C02: the active item's caption, in the same frame as the index commit.
        let rt = rt_with(open_view(Some("Golden hour in the meadow"), 14, true));
        assert_eq!(text(&rt), "Golden hour in the meadow");
        assert_eq!(info(&rt).role, "status");
        let node = a11y_node(&rt);
        assert!(node.contains("\"role\":\"status\""), "{node}");
        assert!(
            node.contains("\"name\":\"Golden hour in the meadow\""),
            "{node}"
        );
        assert!(
            node.contains("\"live-polite\""),
            "UI-306 polite live region: {node}"
        );
    }

    #[test]
    fn fallback_shows_only_while_no_item_registered_a_caption() {
        // AT-C03: no registrations at all -> the fallback "X" (the element always exists, UI-451).
        // Items registered without captions keep the registry empty as well.
        let rt = rt_with(open_view(None, 3, false));
        assert_eq!(text(&rt), "X");
        assert!(info(&rt).text.is_some());
    }

    #[test]
    fn once_any_caption_registered_a_missing_entry_means_no_caption() {
        // AT-C03: another item registered a caption -> the active item without one shows nothing,
        // and the fallback must not survive (L/lightbox-caption.tsx:58-70).
        let rt = rt_with(open_view(None, 3, true));
        assert_eq!(
            text(&rt),
            "",
            "the fallback is gone once the registry has an entry"
        );
        assert_eq!(info(&rt).role, "status", "still a live region (UI-451)");
        let node = a11y_node(&rt);
        assert!(node.contains("\"role\":\"status\""), "{node}");
    }

    #[test]
    fn the_fallback_window_ends_when_an_item_registers() {
        // ramka fills the caption registry in an effect after the first client paint, so the
        // fallback shows until a build reads the registration (L/lightbox-caption.tsx:58-68).
        let mut rt = rt_with(open_view(None, 3, false));
        assert_eq!(text(&rt), "X", "no item has registered yet");
        rt.update(|s, _| s.lb = LightboxState::for_test(open_view(None, 3, true)));
        rt.frame(0.0);
        assert_eq!(
            text(&rt),
            "",
            "the registry wins once an item with a caption registered"
        );
    }

    #[test]
    fn caption_text_changes_in_the_same_frame_as_the_index_commit() {
        // UI-452 / UI-006.
        let mut rt = rt_with(open_view(Some("First"), 14, true));
        assert_eq!(text(&rt), "First");
        rt.update(|s, _| s.lb = LightboxState::for_test(open_view(Some("Second"), 14, true)));
        rt.frame(0.0);
        assert_eq!(text(&rt), "Second");
    }

    #[test]
    fn style_hook_restyles_the_caption_text() {
        // The skin owns size/colour/truncation (UI-618, UI-709, AT-C04).
        struct Styled {
            lb: LightboxState,
        }
        fn styled_view(s: &Styled, cx: &mut Cx<Styled>) -> El {
            let lb = Lb::begin(&s.lb, |s: &mut Styled| &mut s.lb, cx);
            let e = super::caption(&lb)
                .style(|e| e.size(388.0, 16.25))
                .build(cx);
            lb.finish(cx);
            el().key("root").size(400.0, 40.0).child(e)
        }
        let mut rt = Runtime::new(
            Styled {
                lb: LightboxState::for_test(open_view(
                    Some("Hoodoos under a summer sky"),
                    14,
                    true,
                )),
            },
            styled_view,
            (400.0, 40.0),
            Env::new(false, 1.0),
        );
        rt.check_live_only(false);
        rt.frame(0.0);
        let info = rt
            .elements()
            .into_iter()
            .find(|e| e.key.as_deref() == Some("ramka/caption"))
            .unwrap();
        assert_eq!(info.rect[2..], [388.0, 16.25]);
    }
}
