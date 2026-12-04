//! Imperative handle (UI-802: `open(itemId?)`, `close()`, `goTo(itemId)`, `isOpen`). Owner: **I-BIND**.
//! Calls become `Action::Handle(..)` applied at the current lightbox time (the clock of the last `poll`); their
//! effects run on the next `poll` (a handler that calls the handle is non-live, so a follow-up poll runs in the
//! same frame, RUNE-NOTES §3.1).

use ramka_core::{Action, HandleCall, ItemId};

use crate::state::LightboxState;

pub struct Handle<'a> {
    pub(crate) st: &'a mut LightboxState,
}

impl Handle<'_> {
    /// `None` = current item; morphs from its mounted trigger, else fades.
    pub fn open(&mut self, item: Option<ItemId>) {
        self.st.apply(Action::Handle(HandleCall::Open { item }));
    }
    pub fn close(&mut self) {
        self.st.apply(Action::Handle(HandleCall::Close));
    }
    /// Navigate without opening (source `Imperative`).
    pub fn go_to(&mut self, item: ItemId) {
        self.st.apply(Action::Handle(HandleCall::GoTo(item)));
    }
    pub fn is_open(&self) -> bool {
        self.st.view().open
    }
}
