use std::cell::{Cell, RefCell};
use std::rc::Rc;

use pipeline::Grant;

#[derive(Debug)]
pub(crate) struct SlotHolding {
	grant_list: RefCell<Vec<Grant>>,
	run_held: Rc<Cell<u32>>,
	widens: bool,
}

impl SlotHolding {
	pub(crate) fn add(&self, grant: Grant) {
		self.run_held
			.set(self.run_held.get().saturating_add(grant.held()));
		self.grant_list.borrow_mut().push(grant);
	}

	pub(crate) fn held(&self) -> u32 {
		self.grant_list.borrow().iter().map(Grant::held).sum()
	}

	pub(crate) fn new(run_held: &Rc<Cell<u32>>, widens: bool) -> Self {
		Self {
			grant_list: RefCell::default(),
			run_held: Rc::clone(run_held),
			widens,
		}
	}

	pub(crate) const fn widens(&self) -> bool {
		self.widens
	}
}

impl Drop for SlotHolding {
	fn drop(&mut self) {
		self.run_held
			.set(self.run_held.get().saturating_sub(self.held()));
	}
}
