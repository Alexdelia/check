use std::collections::BTreeMap;

use crate::watch::effect::{Effect, effect_of};
use crate::watch::finding::Finding;
use crate::watch::process_state::{Underway, have_passed, is_alive};

const FEW: usize = 64;

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum Order {
	Kept(Vec<u32>),
	Lost,
	Untouched,
}

#[derive(Debug, Default)]
pub(crate) struct UnderwayMap {
	is_lost: bool,
	known_count: usize,
	last_map: BTreeMap<u32, (Underway, Effect)>,
}

impl UnderwayMap {
	pub(crate) fn add(&mut self, one: Underway, finding_list: &[Finding]) {
		if finding_list.is_empty() {
			return;
		}
		self.enter(one, effect_of(finding_list));
	}

	pub(crate) fn await_before(
		&mut self,
		effect: Effect,
		has_happened: impl Fn(u32) -> bool,
	) -> Order {
		let is_awaited = |other| effect.waits_for(other);
		if !self.holds_back(effect) {
			return Order::Untouched;
		}
		let awaited_list: Vec<Underway> = self
			.last_map
			.extract_if(.., |_, (_, other)| is_awaited(*other))
			.map(|(_, (one, _))| one)
			.collect();
		self.is_lost = !have_passed(&awaited_list, has_happened);
		if self.is_lost {
			Order::Lost
		} else {
			Order::Kept(awaited_list.iter().map(|one| one.thread).collect())
		}
	}

	fn enter(&mut self, one: Underway, effect: Effect) {
		let _: Option<_> = self.last_map.insert(one.thread, (one, effect));
		if self.last_map.len() > self.known_count.saturating_mul(2).max(FEW) {
			self.last_map.retain(|thread, _| is_alive(*thread));
			self.known_count = self.last_map.len();
		}
	}

	pub(crate) fn forget(&mut self, thread: u32) {
		let _: Option<_> = self.last_map.remove(&thread);
	}

	pub(crate) fn holds_back(&self, effect: Effect) -> bool {
		!self.is_lost
			&& self
				.last_map
				.values()
				.any(|(_, other)| effect.waits_for(*other))
	}

	pub(crate) fn look(&mut self, one: Underway) {
		self.enter(one, Effect::Looks);
	}
}
