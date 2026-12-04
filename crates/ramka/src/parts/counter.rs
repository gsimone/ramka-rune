//! Counter part (`L/lightbox-counter.tsx`): `current = activeIndex + 1`, `total = itemCount`
//! (`ViewState.counter`), default text `"{current} / {total}"` (`L/lightbox-counter.tsx:41-47`), a
//! consumer formatter receiving `{current, total}` (UI-450), rendered as a polite, atomic live region
//! (UI-306) that updates in the same frame as the index commit (UI-452).
//!
//! Spec: UI-306, UI-450…452. Owner: **B-CHROME**. Key: `keys::counter()`.
//!
//! The published text is exact — no clamping: with 0 items `(current, total) = (1, 0)` renders
//! `"1 / 0"` (UI-450). The part element is the text element itself, so the skin can set its size,
//! colour and `tabular-nums` (UI-618) through `.style(…)`; `role("status")` adds the polite live
//! region (aria-live + atomic in effect: one text value replaces the last).

use rune::{Cx, El};

use crate::ctx::Lb;
use crate::keys;

pub struct Counter<'a, S: 'static> {
    pub(crate) lb: &'a Lb<'a, S>,
    pub(crate) format: Option<Box<dyn Fn(usize, usize) -> String + 'a>>,
    pub(crate) style: Option<Box<dyn Fn(El) -> El + 'a>>,
}

pub fn counter<'a, S: 'static>(lb: &'a Lb<'a, S>) -> Counter<'a, S> {
    Counter {
        lb,
        format: None,
        style: None,
    }
}

impl<'a, S: 'static> Counter<'a, S> {
    /// `|current, total| -> text` (demo: `"{c} of {n}"`, UI-618).
    pub fn format(mut self, f: impl Fn(usize, usize) -> String + 'a) -> Self {
        self.format = Some(Box::new(f));
        self
    }
    pub fn style(mut self, f: impl Fn(El) -> El + 'a) -> Self {
        self.style = Some(Box::new(f));
        self
    }
    pub fn build(self, cx: &mut Cx<S>) -> El {
        let Counter { lb, format, style } = self;
        let (current, total) = lb.view().counter;
        // `L/lightbox-counter.tsx:46-47`: `${current} / ${total}`, or the render prop's text.
        let text = match &format {
            Some(format) => format(current, total),
            None => format!("{current} / {total}"),
        };
        let mut e = rune::text(text).key(keys::counter()).role("status");
        if let Some(f) = style {
            e = f(e);
        }
        let _ = cx;
        e
    }
}

#[cfg(test)]
mod tests {
    use ramka_core::ViewState;
    use rune::{Cx, El, Env, Runtime, el};

    use crate::ctx::Lb;
    use crate::state::LightboxState;

    struct App {
        lb: LightboxState,
    }

    fn open_view(counter: (usize, usize)) -> ViewState {
        ViewState {
            mounted: true,
            open: true,
            active_index: counter.0.saturating_sub(1),
            item_count: counter.1,
            counter,
            ..ViewState::default()
        }
    }

    fn view(s: &App, cx: &mut Cx<App>) -> El {
        let lb = Lb::begin(&s.lb, |s: &mut App| &mut s.lb, cx);
        let e = super::counter(&lb).build(cx);
        lb.finish(cx);
        el().key("root").size(200.0, 60.0).child(e)
    }

    fn rt(view_state: ViewState) -> Runtime<App> {
        let mut rt = Runtime::new(
            App {
                lb: LightboxState::for_test(view_state),
            },
            view,
            (200.0, 60.0),
            Env::new(false, 1.0),
        );
        rt.check_live_only(false);
        rt.frame(0.0);
        rt
    }

    fn text(rt: &Runtime<App>) -> Option<String> {
        rt.elements()
            .into_iter()
            .find(|e| e.key.as_deref() == Some("ramka/counter"))
            .and_then(|e| e.text)
    }

    /// The accessibility tree's compact JSON around the counter node.
    fn a11y_node(rt: &Runtime<App>) -> String {
        let json = rt.accessibility_json().to_string();
        let needle = "\"key\":\"ramka/counter\"";
        let at = json
            .find(needle)
            .unwrap_or_else(|| panic!("counter missing from the a11y tree: {json}"));
        let start = json[..at].rfind('{').expect("node object start");
        let mut end = (start + 200).min(json.len());
        while !json.is_char_boundary(end) {
            end -= 1;
        }
        json[start..end].to_owned()
    }

    #[test]
    fn default_format_is_current_slash_total() {
        // UI-450 / AT-C01: "1 / 12", the default `"{current} / {total}"`.
        let rt = rt(open_view((1, 12)));
        assert_eq!(text(&rt).as_deref(), Some("1 / 12"));
    }

    #[test]
    fn no_clamping_with_zero_items() {
        // UI-450: with 0 items the counter renders "1 / 0".
        let rt = rt(open_view((1, 0)));
        assert_eq!(text(&rt).as_deref(), Some("1 / 0"));
    }

    #[test]
    fn consumer_formatter_receives_current_and_total() {
        // UI-450: the homepage/e2e format is "{current} of {total}" (UI-618, AT-C01).
        struct Fmt {
            lb: LightboxState,
        }
        fn fmt_view(s: &Fmt, cx: &mut Cx<Fmt>) -> El {
            let lb = Lb::begin(&s.lb, |s: &mut Fmt| &mut s.lb, cx);
            let e = super::counter(&lb)
                .format(|c, n| format!("{c} of {n}"))
                .build(cx);
            lb.finish(cx);
            el().key("root").size(200.0, 60.0).child(e)
        }
        let mut rt = Runtime::new(
            Fmt {
                lb: LightboxState::for_test(open_view((2, 14))),
            },
            fmt_view,
            (200.0, 60.0),
            Env::new(false, 1.0),
        );
        rt.check_live_only(false);
        rt.frame(0.0);
        let info = rt
            .elements()
            .into_iter()
            .find(|e| e.key.as_deref() == Some("ramka/counter"))
            .unwrap();
        assert_eq!(info.text.as_deref(), Some("2 of 14"));
    }

    #[test]
    fn is_a_polite_status_live_region() {
        // UI-306: polite live region announcing the counter text.
        let rt = rt(open_view((1, 12)));
        assert_eq!(
            rt.elements()
                .into_iter()
                .find(|e| e.key.as_deref() == Some("ramka/counter"))
                .unwrap()
                .role,
            "status"
        );
        let node = a11y_node(&rt);
        assert!(node.contains("\"role\":\"status\""), "{node}");
        assert!(node.contains("\"name\":\"1 / 12\""), "{node}");
        assert!(
            node.contains("\"live-polite\""),
            "UI-306 polite live region: {node}"
        );
    }

    #[test]
    fn text_updates_in_the_same_frame_as_the_index_commit() {
        // UI-452 / UI-006: no transition, the new text is in the very next frame.
        let mut rt = rt(open_view((1, 12)));
        assert_eq!(text(&rt).as_deref(), Some("1 / 12"));
        rt.update(|s, _| s.lb = LightboxState::for_test(open_view((7, 12))));
        rt.frame(0.0);
        assert_eq!(text(&rt).as_deref(), Some("7 / 12"));
    }

    #[test]
    fn style_hook_restyles_the_text_element() {
        // The skin sets size/colour/tabular numerals here (UI-618, 709).
        struct Styled {
            lb: LightboxState,
        }
        fn styled_view(s: &Styled, cx: &mut Cx<Styled>) -> El {
            let lb = Lb::begin(&s.lb, |s: &mut Styled| &mut s.lb, cx);
            let e = super::counter(&lb).style(|e| e.size(40.0, 14.0)).build(cx);
            lb.finish(cx);
            el().key("root").size(200.0, 60.0).child(e)
        }
        let mut rt = Runtime::new(
            Styled {
                lb: LightboxState::for_test(open_view((1, 12))),
            },
            styled_view,
            (200.0, 60.0),
            Env::new(false, 1.0),
        );
        rt.check_live_only(false);
        rt.frame(0.0);
        let info = rt
            .elements()
            .into_iter()
            .find(|e| e.key.as_deref() == Some("ramka/counter"))
            .unwrap();
        assert_eq!(info.rect[2..], [40.0, 14.0]);
    }
}
