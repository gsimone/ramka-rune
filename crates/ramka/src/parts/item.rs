//! Item part (`L/lightbox-item.tsx`): registers `ItemSpec` (index, itemId, caption) even when not visible
//! (ITM-003); renders content only while `ItemView.visible`; inert/`a11y_hidden` when inactive (ITM-004);
//! `tabpanel`/`group` role (ITM-012); pull transform host when it is the drag target.
//!
//! Spec: ITM-001…012, UI-304. Owner: **B-SLIDES**. Key: `keys::item(i)`.

use std::rc::Rc;

use ramka_core::{ItemId, ItemView};
use rune::{Cx, El};

use crate::ctx::Lb;

pub struct Item<'a, S: 'static> {
    pub(crate) lb: &'a Lb<'a, S>,
    pub(crate) index: usize,
    pub(crate) id: Option<ItemId>,
    pub(crate) caption: Option<Rc<str>>,
    pub(crate) children: Vec<El>,
    pub(crate) style: Option<super::StyleFn<'a, ItemView>>,
}

pub fn item<'a, S: 'static>(lb: &'a Lb<'a, S>, index: usize) -> Item<'a, S> {
    Item {
        lb,
        index,
        id: None,
        caption: None,
        children: Vec::new(),
        style: None,
    }
}

impl<'a, S: 'static> Item<'a, S> {
    pub fn id(mut self, id: ItemId) -> Self {
        self.id = Some(id);
        self
    }
    pub fn caption(mut self, caption: impl Into<Rc<str>>) -> Self {
        self.caption = Some(caption.into());
        self
    }
    pub fn child(mut self, el: El) -> Self {
        self.children.push(el);
        self
    }
    pub fn with_state(mut self, f: impl Fn(El, &ItemView) -> El + 'a) -> Self {
        self.style = Some(Box::new(f));
        self
    }
    pub fn build(self, cx: &mut Cx<S>) -> El {
        let _ = (cx, self.lb, self.index);
        todo!("B-SLIDES")
    }
}

#[cfg(test)]
mod tests {
    #[allow(unused_imports)]
    use super::*;

    #[test]
    #[ignore = "W0 stub: B-SLIDES replaces this with real tests (use LightboxState::for_test + rune::Runtime)"]
    fn placeholder() {}
}
