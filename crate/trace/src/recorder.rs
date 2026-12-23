use std::collections::BTreeSet;
use std::io;

use crate::action::{Action, ActionKind};
use crate::argument::ArgumentKind;
use crate::byte_path::path_buf;
use crate::call::Call;
use crate::cursor::Cursor;
use crate::path_log::PathLog;
use crate::path_use::Moment;
use crate::process_table::{Deed, ProcessTable};
use crate::socket::is_harmless;
use crate::syscall::{Event, event_list};
use crate::trace_text::{Trace, unusable};
use crate::unseen::Unseen;

const ABANDONED: &[u8] = b"???(";
const REPLACED_BY_THREAD: &[u8] = b"+++ superseded by execve";

#[derive(Debug)]
pub(crate) struct Recorder<'folder> {
	daemon_set: BTreeSet<Vec<u8>>,
	folder: &'folder [u8],
	line: u64,
	own_socket_set: BTreeSet<Vec<u8>>,
	path_log: PathLog,
	process_table: ProcessTable,
	unseen_set: BTreeSet<Unseen>,
}

impl<'folder> Recorder<'folder> {
	fn call(&mut self, call: &Call<'_>) -> io::Result<()> {
		if self.process_table.is_empty() {
			self.process_table.start_first(call.process, self.folder);
		}
		self.refresh(call);
		for event in event_list(call)? {
			self.event(call.process, event);
		}
		Ok(())
	}

	fn deed(&mut self, deed: Deed) {
		let line = deed.line;
		let path = deed.action.path;
		let target = deed.action.target;
		match deed.action.kind {
			ActionKind::Bind => {
				let _: bool = self.own_socket_set.insert(path.clone());
				self.path_log.note(path, Moment::Write, true, line);
			}
			ActionKind::Connect => {
				let _: bool = self.daemon_set.insert(path);
			}
			ActionKind::Note { follows, moment } => {
				self.path_log.note(path, moment, follows, line);
			}
			ActionKind::OpenAs => self.path_log.open_as(path, target, line),
			ActionKind::Remove => self.path_log.remove(path, line),
			ActionKind::Rename => self.path_log.rename(path, target, line),
			ActionKind::Symlink => self.path_log.symlink(path, target, line),
		}
	}

	fn event(&mut self, process: u32, event: Event) {
		match event {
			Event::Born {
				child,
				shares_folder,
			} => {
				let deed_list = self.process_table.born(process, child, shares_folder);
				self.every_deed(deed_list);
			}
			Event::Done(action) => self.placed(process, action),
			Event::Enter(path) => self.process_table.enter(process, &path),
			Event::NamedSocket { is_own, name } => {
				let _: bool = if is_own {
					self.own_socket_set.insert(name)
				} else {
					self.daemon_set.insert(name)
				};
			}
			Event::Unseen(unseen) => {
				let _: bool = self.unseen_set.insert(unseen);
			}
		}
	}

	fn every_deed(&mut self, deed_list: Vec<Deed>) {
		for deed in deed_list {
			self.deed(deed);
		}
	}

	pub(crate) fn into_trace(self) -> io::Result<Trace> {
		if self.process_table.is_empty() {
			return Err(unusable("no call was recorded", b""));
		}
		if let Some(deed) = self.process_table.unplaced() {
			return Err(unusable(
				"the folder of a process is unknown, it used",
				&deed.action.path,
			));
		}
		let mut unseen_set = self.unseen_set;
		unseen_set.extend(
			self.daemon_set
				.into_iter()
				.filter(|name| !is_harmless(name) && !self.own_socket_set.contains(name))
				.map(|name| Unseen::Daemon(path_buf(name))),
		);
		Ok(Trace {
			unseen_list: unseen_set.into_iter().collect(),
			..self.path_log.into_trace()
		})
	}

	pub(crate) fn line(&mut self, line: &[u8]) -> io::Result<()> {
		self.line = self.line.saturating_add(1);
		if let Some(call) = Call::parse(line) {
			return self.call(&call);
		}
		if says(line, REPLACED_BY_THREAD) {
			return Err(unusable(
				"a thread replaced its process by a program that is not named",
				b"",
			));
		}
		Ok(())
	}

	pub(crate) fn new(folder: &'folder [u8]) -> Self {
		Self {
			daemon_set: BTreeSet::new(),
			folder,
			line: 0,
			own_socket_set: BTreeSet::new(),
			path_log: PathLog::default(),
			process_table: ProcessTable::default(),
			unseen_set: BTreeSet::new(),
		}
	}

	fn placed(&mut self, process: u32, action: Action) {
		let deed = Deed {
			action,
			line: self.line,
		};
		if let Some(placed) = self.process_table.resolve(process, deed) {
			self.deed(placed);
		}
	}

	fn refresh(&mut self, call: &Call<'_>) {
		let folder = call
			.argument_list
			.iter()
			.find(|argument| argument.kind == ArgumentKind::WorkingFolder)
			.map(|argument| argument.value.as_ref())
			.filter(|path| !path.is_empty());
		if let Some(path) = folder {
			let deed_list = self.process_table.refresh(call.process, path);
			self.every_deed(deed_list);
		}
	}
}

pub(crate) fn is_abandoned(line: &[u8]) -> bool {
	says(line, ABANDONED)
}

fn says(line: &[u8], remark: &[u8]) -> bool {
	let mut cursor = Cursor::new(line);
	let is_of_process = cursor.number().is_some();
	cursor.skip_space();
	is_of_process && cursor.take(remark)
}
