//! The only element key names used anywhere (parts, binding, demo, tests). **Implemented by W0; frozen.**
//! All keys are prefixed `ramka/` (keys share one namespace per window, RUNE-NOTES §3.2).

use ramka_core::{ControlId, FocusTarget, TriggerId};

/// The app's page scroll viewport, the target of `Effect::ScrollPageTo` (ICR D-PAGE-1). Not `ramka/`-prefixed:
/// it is app chrome, so [`focus_target_of`] maps it to `FocusTarget::Other`.
pub const fn page() -> &'static str {
    "page"
}
/// Wrapper returned by the Layer part: full-window, unpadded host of `layer` + `flight`.
pub fn portal() -> &'static str {
    "ramka/portal"
}
/// The modal viewer layer (`modal_tx`, `role("dialog")`, root-fade `live_opacity`).
pub fn layer() -> &'static str {
    "ramka/layer"
}
pub fn backdrop() -> &'static str {
    "ramka/backdrop"
}
/// Content (dialog surface; gesture + key handlers).
pub fn content() -> &'static str {
    "ramka/content"
}
pub fn stage() -> &'static str {
    "ramka/stage"
}
/// Slides scrollport (clip).
/// The slides scrollport's keyboard Tab stop (`Slides::tab_stop`, Chrome's keyboard-focusable scrollers).
pub fn slides_focus() -> &'static str {
    "ramka/slides-focus"
}

pub fn slides() -> &'static str {
    "ramka/slides"
}
/// Slides track (`live_offset` translate).
pub fn track() -> &'static str {
    "ramka/track"
}
pub fn slide(i: usize) -> String {
    format!("ramka/slide-{i}")
}
pub fn item(i: usize) -> String {
    format!("ramka/item-{i}")
}
/// Zoom host (unscaled, `overflow: visible`; the clip is the `slides` scrollport, ICR B-SLIDES-3).
pub fn zoom_host(i: usize) -> String {
    format!("ramka/zoom-host-{i}")
}
/// Zoom wrapper (`live_scale` + `live_offset`).
pub fn zoom_wrapper(i: usize) -> String {
    format!("ramka/zoom-{i}")
}
pub fn media(i: usize) -> String {
    format!("ramka/media-{i}")
}
/// Placeholder layer inside media `i` (PLH).
pub fn placeholder(i: usize) -> String {
    format!("ramka/placeholder-{i}")
}
pub fn trigger(id: TriggerId) -> String {
    format!("ramka/trigger-{}", id.0)
}
pub fn thumb(i: usize) -> String {
    format!("ramka/thumb-{i}")
}
pub fn strip_root() -> &'static str {
    "ramka/strip"
}
pub fn strip_track() -> &'static str {
    "ramka/strip-track"
}
pub fn caption() -> &'static str {
    "ramka/caption"
}
pub fn counter() -> &'static str {
    "ramka/counter"
}
/// A consumer text field inside Content (AT-K07): keys reach it as a typing surface (`UI-112`).
pub fn text_field() -> &'static str {
    "ramka/text-field"
}
pub fn control(c: ControlId) -> String {
    match c {
        ControlId::Close => "ramka/close".to_string(),
        ControlId::Previous => "ramka/previous".to_string(),
        ControlId::Next => "ramka/next".to_string(),
        ControlId::ZoomIn => "ramka/zoom-in".to_string(),
        ControlId::ZoomOut => "ramka/zoom-out".to_string(),
        ControlId::LayoutToggle => "ramka/layout-toggle".to_string(),
        ControlId::Custom(n) => format!("ramka/control-{n}"),
    }
}
/// Owned morph flight (clip box).
pub fn flight() -> &'static str {
    "ramka/flight"
}
pub fn flight_old() -> &'static str {
    "ramka/flight-old"
}
pub fn flight_new() -> &'static str {
    "ramka/flight-new"
}

/// Element key that holds focus for a core [`FocusTarget`] (`None` for targets without a key).
pub fn focus_key(target: FocusTarget) -> Option<String> {
    match target {
        FocusTarget::Content => Some(content().to_string()),
        FocusTarget::Trigger(id) => Some(trigger(id)),
        FocusTarget::Thumb(i) => Some(thumb(i)),
        FocusTarget::Control(c) => Some(control(c)),
        FocusTarget::None | FocusTarget::TextField | FocusTarget::Other => None,
    }
}

/// Inverse of [`focus_key`] for a focused key (`tx.focused()`); unknown keys map to `Other`.
pub fn focus_target_of(key: Option<&str>) -> FocusTarget {
    let Some(key) = key else {
        return FocusTarget::None;
    };
    let fixed = [
        (content(), FocusTarget::Content),
        // A consumer text field inside Content is a typing surface (UI-112, AT-K07).
        (text_field(), FocusTarget::TextField),
        // The slides scrollport as a keyboard-focusable scroller (`Slides::tab_stop`): keys reach
        // Content's handler exactly as from Content itself (no Stage on such a page).
        (slides_focus(), FocusTarget::Content),
        ("ramka/close", FocusTarget::Control(ControlId::Close)),
        ("ramka/previous", FocusTarget::Control(ControlId::Previous)),
        ("ramka/next", FocusTarget::Control(ControlId::Next)),
        ("ramka/zoom-in", FocusTarget::Control(ControlId::ZoomIn)),
        ("ramka/zoom-out", FocusTarget::Control(ControlId::ZoomOut)),
        (
            "ramka/layout-toggle",
            FocusTarget::Control(ControlId::LayoutToggle),
        ),
    ];
    for (k, t) in fixed {
        if key == k {
            return t;
        }
    }
    if let Some(rest) = key.strip_prefix("ramka/trigger-")
        && let Ok(n) = rest.parse::<u64>()
    {
        return FocusTarget::Trigger(TriggerId(n));
    }
    if let Some(rest) = key.strip_prefix("ramka/thumb-")
        && let Ok(n) = rest.parse::<usize>()
    {
        return FocusTarget::Thumb(n);
    }
    if let Some(rest) = key.strip_prefix("ramka/control-")
        && let Ok(n) = rest.parse::<u32>()
    {
        return FocusTarget::Control(ControlId::Custom(n));
    }
    FocusTarget::Other
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_are_prefixed_and_distinct() {
        let all = [
            portal().to_string(),
            layer().to_string(),
            backdrop().to_string(),
            content().to_string(),
            stage().to_string(),
            slides().to_string(),
            track().to_string(),
            slide(3),
            item(3),
            zoom_host(3),
            zoom_wrapper(3),
            media(3),
            placeholder(3),
            trigger(TriggerId(7)),
            thumb(3),
            strip_root().to_string(),
            strip_track().to_string(),
            caption().to_string(),
            counter().to_string(),
            control(ControlId::Close),
            control(ControlId::Custom(2)),
            flight().to_string(),
            flight_old().to_string(),
            flight_new().to_string(),
        ];
        for k in &all {
            assert!(k.starts_with("ramka/"), "{k}");
        }
        let mut sorted = all.to_vec();
        sorted.sort();
        sorted.dedup();
        assert_eq!(sorted.len(), all.len());
    }

    #[test]
    fn focus_keys_round_trip() {
        let targets = [
            FocusTarget::Content,
            FocusTarget::Trigger(TriggerId(11)),
            FocusTarget::Thumb(4),
            FocusTarget::Control(ControlId::Close),
            FocusTarget::Control(ControlId::ZoomIn),
            FocusTarget::Control(ControlId::LayoutToggle),
            FocusTarget::Control(ControlId::Custom(9)),
        ];
        for t in targets {
            let k = focus_key(t).unwrap();
            assert_eq!(focus_target_of(Some(&k)), t, "{k}");
        }
        assert_eq!(focus_target_of(None), FocusTarget::None);
        assert_eq!(focus_target_of(Some("page/tile")), FocusTarget::Other);
        assert_eq!(focus_key(FocusTarget::None), None);
    }
}
