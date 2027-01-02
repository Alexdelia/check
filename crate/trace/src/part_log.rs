use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use once::ContentHash;

use crate::action::Action;
use crate::byte_path::path_buf;
use crate::first_use::FirstUse;
use crate::never_input::is_never_input;
use crate::part::LookCount;
use crate::run_log::RunLog;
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
	is_used: bool,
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
		self.is_used = true;
		let known = self.count_map.entry(name).or_default();
		let counted = match way {
			CountWay::List => &mut known.listed,
			CountWay::Look => &mut known.looked,
			CountWay::Open => &mut known.opened,
		};
		*counted = counted.saturating_add(times);
	}

	pub(crate) fn done(&mut self, action: Action, line: u64, child_list: &[Vec<u8>]) {
		self.is_used = true;
		let is_change_of_before = line < self.begun && action.kind.changes();
		let at = if is_change_of_before { AFTER_ALL } else { line };
		self.run_log.done_with(action, at, child_list);
	}

	pub(crate) fn first_listed(&mut self, folder: Vec<u8>, found: ContentHash, line: u64) {
		self.is_used = true;
		self.run_log.first_listed(folder, found, line);
	}

	pub(crate) fn first_used(&mut self, path: Vec<u8>, first: FirstUse, line: u64) {
		self.is_used = true;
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

	pub(crate) const fn is_used(&self) -> bool {
		self.is_used
	}

	pub(crate) fn know_folder(&mut self, folder: &[u8]) {
		self.is_used = true;
		self.run_log.know_folder(folder);
	}

	pub(crate) fn know_own_socket(&mut self, name_set: &BTreeSet<Vec<u8>>) {
		for name in name_set {
			self.run_log.name_socket(true, name.clone());
		}
	}

	pub(crate) fn merge(&mut self, other: Self) {
		self.is_uncounted |= other.is_uncounted;
		self.is_used |= other.is_used;
		for (name, count) in other.count_map {
			self.count_map.entry(name).or_default().add(count);
		}
		self.run_log.merge(other.run_log);
	}

	pub(crate) fn name_socket(&mut self, is_own: bool, name: Vec<u8>) {
		self.is_used = true;
		self.run_log.name_socket(is_own, name);
	}

	pub(crate) const fn run_log(&self) -> &RunLog {
		&self.run_log
	}

	pub(crate) fn unseen(&mut self, unseen: Unseen) {
		self.is_used = true;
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
