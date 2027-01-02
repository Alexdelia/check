use std::collections::btree_map::Entry;
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use crate::action::{Action, ActionKind};
use crate::byte_path::path_buf;
use crate::first_use::FirstUse;
use crate::name_table::NameTable;
use crate::never_input::is_never_input;
use crate::own_link::LinkWay;
use crate::path_log::PathLog;
use crate::refused::Refused;
use crate::socket::is_harmless;
use crate::test_call::TestCall;
use crate::trace_text::Trace;
use crate::unseen::Unseen;

const ABSTRACT: &[u8] = b"@";

#[derive(Clone, Debug, Default)]
pub(crate) struct RunLog {
	daemon_set: BTreeSet<Vec<u8>>,
	first_listing_map: BTreeMap<Vec<u8>, (u64, NameTable)>,
	first_use_map: BTreeMap<Vec<u8>, (u64, FirstUse)>,
	own_socket_set: BTreeSet<Vec<u8>>,
	path_log: PathLog,
	refused_set: BTreeSet<Refused>,
	test_call_set: BTreeSet<TestCall>,
	unseen_set: BTreeSet<Unseen>,
}

impl RunLog {
	pub(crate) fn appear(&mut self, path: Vec<u8>, line: u64) {
		self.path_log.appear(path, line);
	}

	pub(crate) fn child_list(&self, action: &Action) -> Vec<Vec<u8>> {
		if matches!(action.kind, ActionKind::Rename(_)) {
			self.path_log.own_child_list(&action.path)
		} else {
			Vec::new()
		}
	}

	pub(crate) fn done(&mut self, action: Action, line: u64) {
		let child_list = self.child_list(&action);
		self.done_with(action, line, &child_list);
	}

	pub(crate) fn done_with(&mut self, action: Action, line: u64, child_list: &[Vec<u8>]) {
		let path = action.path;
		let target = action.target;
		match action.kind {
			ActionKind::Bind => {
				self.name_socket(true, path.clone());
				self.path_log.bind(path, line);
			}
			ActionKind::Connect => self.name_socket(false, path),
			ActionKind::Note(moment, follows) => {
				self.path_log.note(path, moment, follows, line);
			}
			ActionKind::OpenAs => self.path_log.open_as(path, target, line),
			ActionKind::Reach => self.reach(path),
			ActionKind::Refuse => self.refuse(path),
			ActionKind::Remove => self.path_log.remove(path, line),
			ActionKind::Rename(landing) => {
				self.path_log
					.rename(path, target, landing, line, child_list);
			}
			ActionKind::Symlink => self.path_log.symlink(path, target, line),
		}
	}

	pub(crate) fn first_listed(&mut self, folder: Vec<u8>, found: NameTable, line: u64) {
		let name = self.path_log.name(folder);
		if !is_never_input(&name) {
			let _: &mut (u64, NameTable) =
				self.first_listing_map.entry(name).or_insert((line, found));
		}
	}

	pub(crate) fn first_used(&mut self, path: Vec<u8>, first: FirstUse, line: u64) {
		let name = self.path_log.name(path);
		if !is_never_input(&name) {
			let _: &mut (u64, FirstUse) = self.first_use_map.entry(name).or_insert((line, first));
		}
	}

	pub(crate) fn has_own_link(&self) -> bool {
		self.path_log.has_own_link()
	}

	pub(crate) fn into_trace(self) -> Trace {
		let mut unseen_set = self.unseen_set;
		unseen_set.extend(
			self.daemon_set
				.into_iter()
				.filter(|name| !is_harmless(name) && !self.own_socket_set.contains(name))
				.map(|name| Unseen::Daemon(path_buf(name))),
		);
		let mut first_use_map: BTreeMap<Vec<u8>, FirstUse> = BTreeMap::new();
		for (name, (_, first)) in self.first_use_map {
			let known = first_use_map
				.entry(self.path_log.name(name))
				.or_insert(first);
			if *known != first {
				*known = FirstUse::default();
			}
		}
		let first_listing_map = earliest_listing_map(&self.path_log, self.first_listing_map);
		let mut trace = self.path_log.into_trace();
		unseen_set.extend(trace.unseen_list.drain(..));
		trace.unseen_list.extend(unseen_set);
		trace.refused_set = self.refused_set;
		trace.test_call_list = self.test_call_set.into_iter().collect();
		trace.first_listing_map = first_listing_map;
		for (name, first) in first_use_map {
			let path = path_buf(name);
			let access = trace.access_map.get(&path).copied();
			if access.is_some_and(|used| first.is_of(used)) {
				trace
					.first_own_map
					.extend(first.own.map(|stamp| (path.clone(), stamp)));
				trace
					.first_seen_map
					.extend(first.seen.map(|stamp| (path, stamp)));
			}
		}
		trace
	}

	pub(crate) fn know_folder(&mut self, folder: &[u8]) {
		self.path_log.know_folder(folder);
	}

	pub(crate) fn link_way(&self, path: Vec<u8>, follows: bool) -> LinkWay {
		self.path_log.link_way(path, follows)
	}

	pub(crate) fn merge(&mut self, other: Self) {
		self.daemon_set.extend(other.daemon_set);
		self.own_socket_set.extend(other.own_socket_set);
		self.refused_set.extend(other.refused_set);
		self.test_call_set.extend(other.test_call_set);
		self.unseen_set.extend(other.unseen_set);
		for (name, first) in other.first_use_map {
			keep_earliest(&mut self.first_use_map, name, first);
		}
		for (name, first) in other.first_listing_map {
			keep_earliest(&mut self.first_listing_map, name, first);
		}
		self.path_log.merge(other.path_log);
	}

	pub(crate) fn name(&self, path: Vec<u8>) -> Vec<u8> {
		self.path_log.name(path)
	}

	pub(crate) fn name_socket(&mut self, is_own: bool, name: Vec<u8>) {
		let _: bool = if is_own {
			self.own_socket_set.insert(name)
		} else {
			self.daemon_set.insert(name)
		};
	}

	pub(crate) fn needed_socket_list(&self) -> Vec<Vec<u8>> {
		self.daemon_set
			.difference(&self.own_socket_set)
			.cloned()
			.collect()
	}

	pub(crate) const fn own_socket_set(&self) -> &BTreeSet<Vec<u8>> {
		&self.own_socket_set
	}

	fn reach(&mut self, name: Vec<u8>) {
		if name.starts_with(ABSTRACT) {
			self.name_socket(false, name);
		} else {
			self.unseen(Unseen::Network(String::from_utf8_lossy(&name).into_owned()));
		}
	}

	fn refuse(&mut self, name: Vec<u8>) {
		let refused = if name.starts_with(ABSTRACT) {
			Refused::Socket(path_buf(name))
		} else {
			Refused::Port(String::from_utf8_lossy(&name).into_owned())
		};
		let _: bool = self.refused_set.insert(refused);
	}

	pub(crate) fn started_test(&mut self, call: TestCall) {
		let _: bool = self.test_call_set.insert(call);
	}

	pub(crate) fn unseen(&mut self, unseen: Unseen) {
		let _: bool = self.unseen_set.insert(unseen);
	}
}

fn earliest_listing_map(
	path_log: &PathLog,
	listing_map: BTreeMap<Vec<u8>, (u64, NameTable)>,
) -> BTreeMap<PathBuf, NameTable> {
	let mut first_map: BTreeMap<Vec<u8>, (u64, NameTable)> = BTreeMap::new();
	for (folder, first) in listing_map {
		keep_earliest(&mut first_map, path_log.name(folder), first);
	}
	first_map
		.into_iter()
		.map(|(folder, (_, found))| (path_buf(folder), found))
		.collect()
}

fn keep_earliest<First>(
	first_map: &mut BTreeMap<Vec<u8>, (u64, First)>,
	name: Vec<u8>,
	first: (u64, First),
) {
	match first_map.entry(name) {
		Entry::Occupied(mut known) => {
			if first.0 < known.get().0 {
				*known.get_mut() = first;
			}
		}
		Entry::Vacant(place) => {
			let _: &mut (u64, First) = place.insert(first);
		}
	}
}
