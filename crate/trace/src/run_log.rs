use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use once::ContentHash;

use crate::action::{Action, ActionKind};
use crate::byte_path::{is_absolute, path_buf};
use crate::first_use::FirstUse;
use crate::never_input::is_never_input;
use crate::path_log::PathLog;
use crate::refused::Refused;
use crate::socket::is_harmless;
use crate::socket_key::SocketKey;
use crate::trace_text::Trace;
use crate::unseen::Unseen;

const ABSTRACT: &[u8] = b"@";

#[derive(Clone, Debug, Default)]
pub(crate) struct RunLog {
	daemon_set: BTreeSet<Vec<u8>>,
	first_listing_map: BTreeMap<Vec<u8>, (u64, ContentHash)>,
	first_use_map: BTreeMap<Vec<u8>, (u64, FirstUse)>,
	own_key_set: BTreeSet<SocketKey>,
	own_socket_set: BTreeSet<Vec<u8>>,
	path_log: PathLog,
	refused_set: BTreeSet<Refused>,
	unseen_set: BTreeSet<Unseen>,
	visited_set: BTreeSet<(SocketKey, Unseen)>,
}

impl RunLog {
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
			ActionKind::Own => self.own(SocketKey::of_bytes(path)),
			ActionKind::Reach => self.reach(path),
			ActionKind::Refuse => self.refuse(path),
			ActionKind::Remove => self.path_log.remove(path, line),
			ActionKind::Rename(landing) => {
				self.path_log
					.rename(path, target, landing, line, child_list);
			}
			ActionKind::Symlink => self.path_log.symlink(path, target, line),
			ActionKind::Visit => self.visit(SocketKey::of_bytes(target), &path),
		}
	}

	pub(crate) fn first_listed(&mut self, folder: Vec<u8>, found: ContentHash, line: u64) {
		let name = self.path_log.name(folder);
		if !is_never_input(&name) {
			let _: &mut (u64, ContentHash) =
				self.first_listing_map.entry(name).or_insert((line, found));
		}
	}

	pub(crate) fn first_used(&mut self, path: Vec<u8>, first: FirstUse, line: u64) {
		let name = self.path_log.name(path);
		if !is_never_input(&name) {
			let _: &mut (u64, FirstUse) = self.first_use_map.entry(name).or_insert((line, first));
		}
	}

	pub(crate) fn has_visited(&self) -> bool {
		!self.visited_set.is_empty()
	}

	pub(crate) fn into_trace(self) -> Trace {
		let mut unseen_set = self.unseen_set;
		unseen_set.extend(
			self.daemon_set
				.into_iter()
				.filter(|name| !is_harmless(name) && !self.own_socket_set.contains(name))
				.map(|name| Unseen::Daemon(path_buf(name))),
		);
		unseen_set.extend(
			self.visited_set
				.into_iter()
				.filter(|(key, _)| !self.own_key_set.contains(key))
				.map(|(_, unseen)| unseen),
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
		let first_listing_map = first_listing_map(&self.path_log, self.first_listing_map);
		let mut trace = self.path_log.into_trace();
		unseen_set.extend(trace.unseen_list.drain(..));
		trace.unseen_list.extend(unseen_set);
		trace.refused_set = self.refused_set;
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

	pub(crate) fn merge(&mut self, other: Self) {
		self.daemon_set.extend(other.daemon_set);
		self.own_socket_set.extend(other.own_socket_set);
		self.own_key_set.extend(other.own_key_set);
		self.visited_set.extend(other.visited_set);
		self.refused_set.extend(other.refused_set);
		self.unseen_set.extend(other.unseen_set);
		for (name, first) in other.first_use_map {
			let known = self.first_use_map.entry(name).or_insert(first);
			if first.0 < known.0 {
				*known = first;
			}
		}
		for (name, first) in other.first_listing_map {
			let known = self.first_listing_map.entry(name).or_insert(first);
			if first.0 < known.0 {
				*known = first;
			}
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

	pub(crate) fn own(&mut self, key: SocketKey) {
		let _: bool = self.own_key_set.insert(key);
	}

	pub(crate) const fn own_key_set(&self) -> &BTreeSet<SocketKey> {
		&self.own_key_set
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

	pub(crate) fn unseen(&mut self, unseen: Unseen) {
		let _: bool = self.unseen_set.insert(unseen);
	}

	fn visit(&mut self, key: SocketKey, name: &[u8]) {
		if is_harmless(name) {
			return;
		}
		let unseen = if name.starts_with(ABSTRACT) || is_absolute(name) {
			Unseen::Daemon(path_buf(name.to_vec()))
		} else {
			Unseen::Network(String::from_utf8_lossy(name).into_owned())
		};
		let _: bool = self.visited_set.insert((key, unseen));
	}
}

fn first_listing_map(
	path_log: &PathLog,
	listing_map: BTreeMap<Vec<u8>, (u64, ContentHash)>,
) -> BTreeMap<PathBuf, ContentHash> {
	let mut found_map: BTreeMap<PathBuf, Option<ContentHash>> = BTreeMap::new();
	for (folder, (_, found)) in listing_map {
		let known = found_map
			.entry(path_buf(path_log.name(folder)))
			.or_insert(Some(found));
		if *known != Some(found) {
			*known = None;
		}
	}
	found_map
		.into_iter()
		.filter_map(|(folder, found)| found.map(|hash| (folder, hash)))
		.collect()
}
