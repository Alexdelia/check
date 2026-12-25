use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Origin {
	Born,
	Heard,
}

#[derive(Debug, Default)]
pub(crate) struct LivingProcess {
	ended_before_birth_set: BTreeSet<u32>,
	origin_map: BTreeMap<u32, Origin>,
}

impl LivingProcess {
	pub(crate) fn born(&mut self, process: u32) {
		if !self.ended_before_birth_set.remove(&process) {
			let _: Option<Origin> = self.origin_map.insert(process, Origin::Born);
		}
	}

	pub(crate) fn ended(&mut self, process: u32) {
		if self.origin_map.remove(&process) != Some(Origin::Born) {
			let _: bool = self.ended_before_birth_set.insert(process);
		}
	}

	pub(crate) fn first(&self) -> Option<u32> {
		self.origin_map.keys().next().copied()
	}

	pub(crate) fn heard(&mut self, process: u32) {
		let _: &mut Origin = self.origin_map.entry(process).or_insert(Origin::Heard);
	}
}
