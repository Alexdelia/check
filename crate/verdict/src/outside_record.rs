use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::OutsideInput;

#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct OutsideRecord {
	any_view: OutsideMark,
	disk_only: OutsideMark,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct JudgedChange {
	pub base: String,
	pub touched_set: BTreeSet<String>,
}

#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
struct OutsideMark {
	name_set: BTreeSet<String>,
	passed: Option<JudgedChange>,
}

impl JudgedChange {
	fn holds_what_is_left_out_of(&self, other: &Self) -> bool {
		self.base == other.base && self.touched_set.is_subset(&other.touched_set)
	}
}

impl OutsideMark {
	fn is_lost(&self, current: &OutsideInput, change: Option<&JudgedChange>) -> bool {
		self.name_set.iter().any(|name| !current.contains(name))
			|| self.passed.as_ref().is_some_and(|passed| {
				!change.is_some_and(|judged| passed.holds_what_is_left_out_of(judged))
			})
	}

	fn pass(&mut self, change: &JudgedChange) {
		if !self.name_set.is_empty() || self.passed.is_some() {
			self.name_set.clear();
			self.passed = Some(change.clone());
		}
	}
}

impl OutsideRecord {
	#[must_use]
	pub fn is_lost(
		&self,
		current: &OutsideInput,
		change: Option<&JudgedChange>,
		is_disk: bool,
	) -> bool {
		self.any_view.is_lost(current, change)
			|| (is_disk && self.disk_only.is_lost(current, change))
	}

	#[must_use]
	pub fn passed(mut self, change: &JudgedChange, is_disk: bool) -> Self {
		self.any_view.pass(change);
		if is_disk {
			self.disk_only.pass(change);
		}
		self
	}

	#[must_use]
	pub fn with(mut self, current: &OutsideInput) -> Self {
		self.any_view
			.name_set
			.extend(current.any_view_set.iter().cloned());
		self.disk_only
			.name_set
			.extend(current.disk_only_set.iter().cloned());
		self
	}
}
