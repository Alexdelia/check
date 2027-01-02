use std::collections::BTreeSet;

use capture::StepEnd;

use crate::{Changed, Part};

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PartedEnd {
	pub changed_list: Vec<Changed>,
	pub end: StepEnd,
	pub part_list: Vec<Part>,
}

impl PartedEnd {
	fn has_followed_all_above(&self, part: &Part) -> bool {
		let mut seen_set = BTreeSet::new();
		let mut waiting_list: Vec<(u32, usize)> = part.parent.into_iter().collect();
		while let Some(name) = waiting_list.pop() {
			if !seen_set.insert(name) {
				continue;
			}
			let mut is_known = false;
			for above in self.part_list.iter().filter(|known| known.name() == name) {
				if !above.is_complete() {
					return false;
				}
				is_known = true;
				waiting_list.extend(above.parent);
			}
			if !is_known {
				return false;
			}
		}
		true
	}

	#[must_use]
	pub fn is_kept(&self, part: &Part) -> bool {
		part.is_complete() && !part.is_open && self.has_followed_all_above(part)
	}

	#[must_use]
	pub fn part_list_of(&self, process: u32, document_count: usize) -> Option<Vec<&Part>> {
		let part_list: Vec<&Part> = self
			.part_list
			.iter()
			.filter(|part| part.process == process)
			.collect();
		let is_in_step = part_list.len() == document_count.saturating_add(1)
			&& part_list
				.iter()
				.enumerate()
				.all(|(at, part)| part.number == at);
		is_in_step.then_some(part_list)
	}
}
