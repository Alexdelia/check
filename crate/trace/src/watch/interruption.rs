use std::collections::BTreeSet;

use launcher::{can_be_handled, comes_by_itself, is_handler_told};

use crate::watch::finding::Finding;
use crate::watch::tally::Tally;

const HANG_UP: u64 = 1;
const HIGHEST: u64 = 64;
const STOP_LIST: [u64; 4] = [19, 20, 21, 22];
const TERMINAL_LIST: [u64; 7] = [1, 2, 3, 20, 21, 22, 29];
const TIME_LIMIT: u64 = 24;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum SignalNews {
	CutsCalls { process: u32, signal: u64 },
	Sent(u64),
	SentToNoHandler { process: u32, signal: u64 },
	SentUnknown,
}

#[derive(Debug, Default)]
pub(crate) struct Interruption {
	coming: BTreeSet<u64>,
	cutter_set: BTreeSet<(u64, u32)>,
	spared_set: BTreeSet<(u64, u32)>,
}

impl Interruption {
	pub(crate) fn add(&mut self, news: SignalNews) {
		match news {
			SignalNews::CutsCalls { process, signal } => {
				let _: bool = self.cutter_set.insert((signal, process));
				if self.spared_set.contains(&(signal, process)) {
					self.come(signal);
				}
			}
			SignalNews::Sent(signal) => self.come(signal),
			SignalNews::SentToNoHandler { process, signal } => {
				let _: bool = self.spared_set.insert((signal, process));
				if !is_handler_told(signal) || self.cutter_set.contains(&(signal, process)) {
					self.come(signal);
				}
			}
			SignalNews::SentUnknown => self.coming.extend(1..=HIGHEST),
		}
	}

	pub(crate) fn at_the_start(has_a_time_limit: bool) -> Self {
		Self {
			coming: has_a_time_limit.then_some(TIME_LIMIT).into_iter().collect(),
			..Self::default()
		}
	}

	fn come(&mut self, signal: u64) {
		let _: bool = self.coming.insert(signal);
		if STOP_LIST.contains(&signal) {
			let _: bool = self.coming.insert(HANG_UP);
		}
	}

	fn cuts(&self, signal: u64) -> bool {
		!is_handler_told(signal)
			|| self
				.cutter_set
				.range((signal, 0)..=(signal, u32::MAX))
				.next()
				.is_some()
	}

	pub(crate) fn has_cut_a_call(&self, tally: &Tally, are_calls_held: bool) -> bool {
		let may_be_cut = !are_calls_held || tally.misses_a_call();
		!tally.has_an_end() || (may_be_cut && self.may_have_happened())
	}

	pub(crate) fn hear(&mut self, news: Option<SignalNews>) {
		if let Some(known) = news {
			self.add(known);
		}
	}

	pub(crate) fn may_have_happened(&self) -> bool {
		(1..=HIGHEST)
			.filter(|signal| can_be_handled(*signal))
			.any(|signal| {
				let came = comes_by_itself(signal) || self.coming.contains(&signal);
				came && self.cuts(signal)
			})
	}

	pub(crate) fn meet(&mut self, finding_list: &[Finding]) {
		if finding_list.iter().any(Finding::opens_a_terminal) {
			self.coming.extend(TERMINAL_LIST);
		}
	}
}
