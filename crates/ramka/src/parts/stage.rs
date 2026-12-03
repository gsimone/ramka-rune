//! Stage part (`L/lightbox-stage.tsx`): optional region scoping zoom/pan keys and pull (UI-102,
//! GES-201); registers `set_has_stage` and its measurement. Owner: **B-SLIDES**. Key: `keys::stage()`.

use rune::{Cx, El};

use crate::ctx::Lb;

pub struct Stage<'a, S: 'static> {
    pub(crate) lb: &'a Lb<'a, S>,
    pub(crate) children: Vec<El>,
}

pub fn stage<'a, S: 'static>(lb: &'a Lb<'a, S>) -> Stage<'a, S> {
    Stage {
        lb,
        children: Vec::new(),
    }
}

impl<'a, S: 'static> Stage<'a, S> {
    pub fn child(mut self, el: El) -> Self {
        self.children.push(el);
        self
    }
    pub fn build(self, cx: &mut Cx<S>) -> El {
        let _ = (cx, self.lb);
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
