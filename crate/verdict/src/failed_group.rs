use std::collections::{BTreeMap, BTreeSet};
use std::io;

use jiff::Timestamp;
use once::Key;

use crate::{CheckMemory, Failure};

#[derive(Debug)]
pub struct FailedGroup<'run> {
	is_current_map: BTreeMap<Key, bool>,
	memory: &'run CheckMemory,
	now: Timestamp,
	unit_set: BTreeSet<Key>,
}

impl<'run> FailedGroup<'run> {
	pub fn is_current(&mut self, failure: &Failure) -> io::Result<bool> {
		let Some(group) = failure.group else {
			return Ok(true);
		};
		if let Some(is_current) = self.is_current_map.get(&group) {
			return Ok(*is_current);
		}
		let is_current = self
			.memory
			.group(&group, self.now)?
			.is_some_and(|unit_list| unit_list.iter().all(|unit| self.unit_set.contains(unit)));
		let _: Option<bool> = self.is_current_map.insert(group, is_current);
		Ok(is_current)
	}

	#[must_use]
	pub const fn new(memory: &'run CheckMemory, unit_set: BTreeSet<Key>, now: Timestamp) -> Self {
		Self {
			is_current_map: BTreeMap::new(),
			memory,
			now,
			unit_set,
		}
	}
}
