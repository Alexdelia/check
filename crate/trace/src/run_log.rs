use std::collections::{BTreeMap, BTreeSet};

use crate::action::{Action, ActionKind};
use crate::byte_path::path_buf;
use crate::first_use::FirstUse;
use crate::name_table::NameTable;
use crate::never_input::is_never_input;
use crate::path_log::PathLog;
use crate::refused::Refused;
use crate::socket::is_harmless;
use crate::test_call::TestCall;
use crate::trace_text::Trace;
use crate::unseen::Unseen;

const ABSTRACT: &[u8] = b"@";

#[derive(Debug, Default)]
pub(crate) struct RunLog {
	daemon_set: BTreeSet<Vec<u8>>,
	first_listing_map: BTreeMap<Vec<u8>, NameTable>,
	first_use_map: BTreeMap<Vec<u8>, FirstUse>,
	own_socket_set: BTreeSet<Vec<u8>>,
	path_log: PathLog,
	refused_set: BTreeSet<Refused>,
	test_call_set: BTreeSet<TestCall>,
	unseen_set: BTreeSet<Unseen>,
}

impl RunLog {
	pub(crate) fn done(&mut self, action: Action, line: u64) {
		let path = action.path;
		let target = action.target;
		match action.kind {
			ActionKind::Bind => {
				self.name_socket(true, path.clone());
				self.path_log.bind(path, line);
			}
			ActionKind::Connect => self.name_socket(false, path),
			ActionKind::Note { follows, moment } => {
				self.path_log.note(path, moment, follows, line);
			}
			ActionKind::OpenAs => self.path_log.open_as(path, target, line),
			ActionKind::Reach => self.reach(path),
			ActionKind::Refuse => self.refuse(path),
			ActionKind::Remove => self.path_log.remove(path, line),
			ActionKind::Rename(landing) => self.path_log.rename(path, target, landing, line),
			ActionKind::Symlink => self.path_log.symlink(path, target, line),
		}
	}

	pub(crate) fn first_listed(&mut self, folder: Vec<u8>, found: NameTable) {
		let name = self.path_log.name(folder);
		if !is_never_input(&name) {
			let _: &mut NameTable = self.first_listing_map.entry(name).or_insert(found);
		}
	}

	pub(crate) fn first_used(&mut self, path: Vec<u8>, first: FirstUse) {
		let name = self.path_log.name(path);
		if !is_never_input(&name) {
			let _: &mut FirstUse = self.first_use_map.entry(name).or_insert(first);
		}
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
		for (name, first) in self.first_use_map {
			let known = first_use_map
				.entry(self.path_log.name(name))
				.or_insert(first);
			if *known != first {
				*known = FirstUse::default();
			}
		}
		let mut trace = self.path_log.into_trace();
		unseen_set.extend(trace.unseen_list.drain(..));
		trace.unseen_list.extend(unseen_set);
		trace.refused_set = self.refused_set;
		trace.test_call_list = self.test_call_set.into_iter().collect();
		trace.first_listing_map = self
			.first_listing_map
			.into_iter()
			.map(|(folder, found)| (path_buf(folder), found))
			.collect();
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

	pub(crate) fn name_socket(&mut self, is_own: bool, name: Vec<u8>) {
		let _: bool = if is_own {
			self.own_socket_set.insert(name)
		} else {
			self.daemon_set.insert(name)
		};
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
