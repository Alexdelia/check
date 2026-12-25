use setting::Check;

use crate::cargo_folder::cargo_folder;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct SlotDemand {
	pub count: u32,
	pub widens: bool,
}

impl SlotDemand {
	pub(crate) fn of(check: &Check) -> Self {
		Self {
			count: check.slot.unwrap_or(1),
			widens: cargo_folder(check).is_some() && !check.is_slot_fixed,
		}
	}
}
