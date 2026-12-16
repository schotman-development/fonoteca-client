//! The rules a new smart playlist starts from, handed from the page that made them (the Tracks
//! filters) to the editor, which takes them once.

use std::cell::RefCell;
use std::rc::Rc;

use crate::rules::Group;
use crate::smart::Rule;

#[derive(Clone, Default)]
pub struct SmartStart(Rc<RefCell<Option<Group<Rule>>>>);

impl SmartStart {
    pub fn put(&self, rules: Group<Rule>) {
        *self.0.borrow_mut() = Some(rules);
    }

    pub fn take(&self) -> Option<Group<Rule>> {
        self.0.borrow_mut().take()
    }
}
