use std::io;

use crate::action::Action;
use crate::argument::ArgumentKind;
use crate::byte_path::parent;
use crate::call::Call;
use crate::cursor::Cursor;
use crate::living_process::LivingProcess;
use crate::process_table::{Deed, ProcessTable};
use crate::run_log::RunLog;
use crate::syscall::{Event, event_list};
use crate::trace_text::{Trace, unusable};

const END_LIST: [&[u8]; 2] = [b"+++ exited with ", b"+++ killed by "];
const REPLACED_BY_THREAD: &[u8] = b"+++ superseded by execve";

#[derive(Debug)]
pub(crate) struct Recorder<'folder> {
	folder: &'folder [u8],
	line: u64,
	living_process: LivingProcess,
	process_table: ProcessTable,
	run_log: RunLog,
}

impl<'folder> Recorder<'folder> {
	fn call(&mut self, call: &Call<'_>) -> io::Result<()> {
		if self.process_table.is_empty() {
			self.process_table.start_first(call.process, self.folder);
		}
		self.living_process.heard(call.process);
		self.know_folder(call);
		self.refresh(call);
		for event in event_list(call)? {
			self.event(call.process, event);
		}
		Ok(())
	}

	fn event(&mut self, process: u32, event: Event) {
		match event {
			Event::Born {
				child,
				shares_folder,
			} => {
				self.living_process.born(child);
				let deed_list = self.process_table.born(process, child, shares_folder);
				self.every_deed(deed_list);
			}
			Event::Done(action) => self.placed(process, action),
			Event::Enter(path) => self.process_table.enter(process, &path),
			Event::NamedSocket { is_own, name } => self.run_log.name_socket(is_own, name),
			Event::Unseen(unseen) => self.run_log.unseen(unseen),
		}
	}

	fn every_deed(&mut self, deed_list: Vec<Deed>) {
		for deed in deed_list {
			self.run_log.done(deed.action, deed.line);
		}
	}

	pub(crate) fn into_trace(self) -> io::Result<Trace> {
		if self.process_table.is_empty() {
			return Err(unusable(
				"no call was recorded, is tracing allowed here?",
				b"",
			));
		}
		if let Some(deed) = self.process_table.unplaced() {
			return Err(unusable(
				"the folder of a process is unknown, it used",
				&deed.action.path,
			));
		}
		if let Some(process) = self.living_process.first() {
			return Err(unusable(
				"the tracer stopped before the end of process",
				process.to_string().as_bytes(),
			));
		}
		Ok(self.run_log.into_trace())
	}

	fn know_folder(&mut self, call: &Call<'_>) {
		for argument in &call.argument_list {
			if argument.is_descriptor() {
				self.run_log.know_folder(&argument.value);
			}
		}
		self.run_log.know_folder(parent(&call.real_path));
	}

	pub(crate) fn line(&mut self, line: &[u8]) -> io::Result<()> {
		self.line = self.line.saturating_add(1);
		if let Some(call) = Call::parse(line) {
			return self.call(&call);
		}
		if let Some(process) = ended_process(line) {
			self.living_process.ended(process);
		}
		if remark(line).is_some_and(|(_, text)| text.starts_with(REPLACED_BY_THREAD)) {
			return Err(unusable(
				"a thread replaced its process by a program that is not named",
				b"",
			));
		}
		Ok(())
	}

	pub(crate) fn new(folder: &'folder [u8]) -> Self {
		Self {
			folder,
			line: 0,
			living_process: LivingProcess::default(),
			process_table: ProcessTable::default(),
			run_log: RunLog::default(),
		}
	}

	fn placed(&mut self, process: u32, action: Action) {
		let deed = Deed {
			action,
			line: self.line,
		};
		if let Some(placed) = self.process_table.resolve(process, deed) {
			self.run_log.done(placed.action, placed.line);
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

fn ended_process(line: &[u8]) -> Option<u32> {
	let (process, text) = remark(line)?;
	END_LIST
		.iter()
		.any(|end| text.starts_with(end))
		.then_some(process)
}

fn remark(line: &[u8]) -> Option<(u32, &[u8])> {
	let mut cursor = Cursor::new(line);
	let process = cursor.number()?;
	cursor.skip_space();
	Some((process, cursor.rest()))
}
