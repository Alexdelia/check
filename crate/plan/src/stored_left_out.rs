use std::io;

use jiff::Timestamp;
use setting::{Check, UnitRule};
use verdict::{Remark, VerdictStore};

use crate::PlanState;
use crate::unread_store::UnreadStore;

pub(crate) fn left_out_warning(
	check: &Check,
	state: &PlanState,
	store: Option<&VerdictStore>,
	now: Timestamp,
) -> io::Result<Option<String>> {
	let (UnitRule::Directory(_), PlanState::Ready(ready), Some(known)) =
		(&check.unit, state, store)
	else {
		return Ok(None);
	};
	let count = known
		.left_out_set(&ready.passed_list, now)
		.map_err(|error| UnreadStore::error(known, error))?
		.len();
	Ok((count > 0).then(|| Remark::left_out(&check.name, count).message))
}
