use std::io;

use once::Key;
use setting::Check;
use workspace::View;

use crate::PlanState;

#[derive(Clone, Debug)]
pub struct PlannedCheck {
	pub check: Check,
	pub state: PlanState,
}

impl PlannedCheck {
	pub fn key_list(&self, _view: &View<'_>) -> io::Result<Vec<Option<Key>>> {
		unimplemented!()
	}
}
