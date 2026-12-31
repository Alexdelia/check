use std::collections::{BTreeMap, BTreeSet};

use tree::Stamp;

use crate::Access;
use crate::action::{Action, ActionKind};
use crate::byte_path::path_buf;
use crate::never_input::is_never_input;
use crate::path_log::PathLog;
use crate::refused::Refused;
use crate::socket::is_harmless;
use crate::trace_text::Trace;
use crate::unseen::Unseen;

const ABSTRACT: &[u8] = b"@";

#[derive(Debug, Default)]
pub(crate) struct RunLog {
	daemon_set: BTreeSet<Vec<u8>>,
	first_seen_map: BTreeMap<Vec<u8>, Stamp>,
	own_socket_set: BTreeSet<Vec<u8>>,
	path_log: PathLog,
	refused_set: BTreeSet<Refused>,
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

	pub(crate) fn first_seen(&mut self, path: Vec<u8>, stamp: Stamp) {
		if !is_never_input(&path) {
			let _: &mut Stamp = self.first_seen_map.entry(path).or_insert(stamp);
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
		let mut trace = self.path_log.into_trace();
		unseen_set.extend(trace.unseen_list.drain(..));
		trace.unseen_list.extend(unseen_set);
		trace.refused_set = self.refused_set;
		trace.first_seen_map = self
			.first_seen_map
			.into_iter()
			.map(|(name, stamp)| (path_buf(name), stamp))
			.filter(|(path, _)| {
				let access = trace.access_map.get(path);
				access.is_some_and(|used| *used != Access::Absent)
			})
			.collect();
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

	pub(crate) fn unseen(&mut self, unseen: Unseen) {
		let _: bool = self.unseen_set.insert(unseen);
	}
}
