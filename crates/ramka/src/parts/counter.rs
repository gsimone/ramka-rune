//! Counter part (`L/lightbox-counter.tsx`): polite live region, default format `"{current} / {total}"` from
//! `ViewState.counter`. Spec: UI-450…452. Owner: **B-CHROME**. Key: `keys::counter()`.

use rune::{Cx, El};

use crate::ctx::Lb;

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
        let _ = (cx, self.lb);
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
