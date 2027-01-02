use std::collections::BTreeMap;
use std::path::PathBuf;

use crate::action::{Action, ActionKind};
use crate::byte_path::path_buf;
use crate::first_use::FirstUse;
use crate::name_table::NameTable;
use crate::never_input::is_never_input;
use crate::part::LookCount;
use crate::run_log::RunLog;
use crate::test_call::TestCall;
use crate::trace_text::Trace;
use crate::unseen::Unseen;

const AFTER_ALL: u64 = u64::MAX >> 3;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum CountWay {
	List,
	Look,
	Open,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct PartLog {
	begun: u64,
	count_map: BTreeMap<Vec<u8>, LookCount>,
	is_uncounted: bool,
	run_log: RunLog,
}

impl PartLog {
	pub(crate) const fn begin_at(&mut self, line: u64) {
		self.begun = line;
	}

	pub(crate) fn count(&mut self, path: &[u8], way: CountWay, times: u32) {
		let name = self.run_log.name(path.to_vec());
		if is_never_input(&name) {
			return;
		}
		let known = self.count_map.entry(name).or_default();
		let counted = match way {
			CountWay::List => &mut known.listed,
			CountWay::Look => &mut known.looked,
			CountWay::Open => &mut known.opened,
		};
		*counted = counted.saturating_add(times);
	}

	pub(crate) fn done(&mut self, action: Action, line: u64, child_list: &[Vec<u8>]) {
		let is_change_of_before = line < self.begun && action.kind.changes();
		let at = if is_change_of_before { AFTER_ALL } else { line };
		if action.kind == ActionKind::Symlink {
			self.run_log.appear(action.path, at);
		} else {
			self.run_log.done_with(action, at, child_list);
		}
	}

	pub(crate) fn first_listed(&mut self, folder: Vec<u8>, found: NameTable, line: u64) {
		self.run_log.first_listed(folder, found, line);
	}

	pub(crate) fn first_used(&mut self, path: Vec<u8>, first: FirstUse, line: u64) {
		self.run_log.first_used(path, first, line);
	}

	pub(crate) fn into_trace(self) -> (Trace, BTreeMap<PathBuf, LookCount>) {
		let mut look_map: BTreeMap<Vec<u8>, LookCount> = BTreeMap::new();
		if !self.is_uncounted {
			for (name, count) in self.count_map {
				look_map
					.entry(self.run_log.name(name))
					.or_default()
					.add(count);
			}
		}
		let counted = look_map
			.into_iter()
			.map(|(name, count)| (path_buf(name), count))
			.collect();
		(self.run_log.into_trace(), counted)
	}

	pub(crate) fn know_folder(&mut self, folder: &[u8]) {
		self.run_log.know_folder(folder);
	}

	pub(crate) fn know_own_socket(&mut self, name_list: Vec<Vec<u8>>) {
		for name in name_list {
			self.run_log.name_socket(true, name);
		}
	}

	pub(crate) fn merge(&mut self, other: Self) {
		self.is_uncounted |= other.is_uncounted;
		for (name, count) in other.count_map {
			self.count_map.entry(name).or_default().add(count);
		}
		self.run_log.merge(other.run_log);
	}

	pub(crate) fn name_socket(&mut self, is_own: bool, name: Vec<u8>) {
		self.run_log.name_socket(is_own, name);
	}

	pub(crate) const fn run_log(&self) -> &RunLog {
		&self.run_log
	}

	pub(crate) fn started_test(&mut self, call: TestCall) {
		self.run_log.started_test(call);
	}

	pub(crate) fn unseen(&mut self, unseen: Unseen) {
		self.is_uncounted |= matches!(unseen, Unseen::AsyncRing | Unseen::NotFollowed(_));
		self.run_log.unseen(unseen);
	}
}

impl LookCount {
	pub(crate) const fn add(&mut self, other: Self) {
		self.listed = self.listed.saturating_add(other.listed);
		self.looked = self.looked.saturating_add(other.looked);
		self.opened = self.opened.saturating_add(other.opened);
	}
}
