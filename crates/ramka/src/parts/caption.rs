//! Caption part (`L/lightbox-caption.tsx`): polite live region showing `ViewState.caption`, children as the
//! pre-registration fallback. Spec: UI-450…452. Owner: **B-CHROME**. Key: `keys::caption()`.

use rune::{Cx, El};

use crate::ctx::Lb;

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
