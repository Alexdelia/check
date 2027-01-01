use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::pin::pin;

use capture::{Call, LocalFuture, Step};
use futures::future::{Either, select};
use tokio::sync::{Semaphore, SemaphorePermit};

use crate::CommandRequest;
use crate::answer::{Answer, CallEnd};
use crate::argv::{ArgvPlace, Word};
use crate::breakage::{broken, too_many_file};
use crate::call_line::CallLine;
use crate::call_outcome::{CallOutcome, EndedCall};
use crate::call_place::{CallPlace, copied_list};
use crate::call_text::CallText;
use crate::target::Target;
use crate::unit_file::UnitFile;

pub(crate) struct ToolRun<'run> {
	halt: Semaphore,
	request: &'run CommandRequest<'run>,
	started: Cell<usize>,
	text_map: RefCell<BTreeMap<usize, String>>,
}

enum Turn<'run> {
	Closed,
	Granted(Option<SemaphorePermit<'run>>),
	Halted,
}

impl<'run> ToolRun<'run> {
	fn call(&self, word_list: &[Word], folder: PathBuf) -> Call {
		let mut text_list = word_list.iter().map(Word::text);
		let program = text_list.next().unwrap_or_default();
		self.request.env_list.iter().fold(
			Call::new(program, folder)
				.argument_list(text_list)
				.env_clear(),
			|call, (name, value)| call.env(name, value),
		)
	}

	pub(crate) fn is_halted(&self) -> bool {
		self.halt.is_closed()
	}

	fn label(&self, number: usize) -> String {
		let name = &self.request.check.name;
		if number == 1 {
			name.clone()
		} else {
			format!("{name}.{number}")
		}
	}

	pub(crate) fn new(request: &'run CommandRequest<'run>) -> Self {
		Self {
			halt: Semaphore::new(0),
			request,
			started: Cell::new(0),
			text_map: RefCell::new(BTreeMap::new()),
		}
	}

	fn number(&self) -> usize {
		let number = self.started.get().saturating_add(1);
		self.started.set(number);
		number
	}

	pub(crate) fn run<'call>(
		&'call self,
		line: &'call CallLine,
		target: Target,
	) -> LocalFuture<'call, (Target, Option<CallEnd>)> {
		Box::pin(async move {
			let _permit = match self.turn(&target).await {
				Turn::Closed => {
					self.halt.close();
					return (target, Some(CallEnd::Stopped));
				}
				Turn::Granted(permit) => permit,
				Turn::Halted => return (target, None),
			};
			let end = self.started_call(line, &target).await;
			if !matches!(end, CallEnd::Judged(_)) {
				self.halt.close();
			}
			(target, Some(end))
		})
	}

	fn started_call<'call>(
		&'call self,
		line: &'call CallLine,
		target: &'call Target,
	) -> LocalFuture<'call, CallEnd> {
		Box::pin(async move {
			let directory = target.directory(self.request);
			let argv = line.argv_in(directory);
			let unit_file = match target {
				Target::Directory(folder) => UnitFile::of(self.request, argv, folder),
				Target::FileList(_) | Target::Probe(_) | Target::Project => UnitFile::Unasked,
			};
			let number = self.number();
			let unit_list = match unit_file {
				UnitFile::Given(file_list) => Some(file_list),
				UnitFile::Nothing => return CallEnd::Judged(Answer::nothing()),
				UnitFile::TooMany(count) => {
					let message = too_many_file(directory, count);
					self.write(number, message.clone());
					return CallEnd::Broken(broken(message));
				}
				UnitFile::Unasked => None,
			};
			let place = match CallPlace::of(self.request, target).await {
				Ok(place) => place,
				Err(message) => {
					self.write(number, message.clone());
					return CallEnd::Broken(broken(message));
				}
			};
			let word_list = self.word_list(argv, target, unit_list.as_deref(), &place);
			let call = self.call(&word_list, place.folder.clone());
			let label = self.label(number);
			let step_end = self.request.step.run(Step::new(&label, call)).await;
			let program = word_list.first().map_or_else(String::new, |word| {
				word.text().to_string_lossy().into_owned()
			});
			let outcome = EndedCall {
				check: self.request.check,
				command: self.request.command,
				directory,
				is_unit: matches!(target, Target::Directory(_)),
				place: &place,
				program: &program,
				project_file: self.request.project_file,
			}
			.outcome(step_end)
			.await;
			place.discard().await;
			self.write(number, self.text_of(&word_list, target, &outcome));
			outcome.end
		})
	}

	pub(crate) fn text(&self) -> String {
		self.text_map
			.borrow()
			.values()
			.map(String::as_str)
			.collect::<Vec<_>>()
			.join("\n")
	}

	fn text_of(&self, word_list: &[Word], target: &Target, outcome: &CallOutcome) -> String {
		CallText {
			copied_list: copied_list(self.request, target).unwrap_or_default(),
			folder: match target {
				Target::Directory(directory) => Some(directory),
				Target::FileList(_) | Target::Probe(_) => Some(target.directory(self.request))
					.filter(|folder| *folder != self.request.check.directory),
				Target::Project => None,
			},
			output: &outcome.output,
			remark: outcome.remark.as_deref(),
			word_list,
		}
		.text()
	}

	fn turn<'call>(&'call self, target: &'call Target) -> LocalFuture<'call, Turn<'run>> {
		Box::pin(async move {
			if self.is_halted() {
				return Turn::Halted;
			}
			if !target.takes_permit() {
				return Turn::Granted(None);
			}
			let halted = pin!(self.halt.acquire());
			let permit = pin!(self.request.permit.acquire());
			match select(halted, permit).await {
				Either::Left(_) => Turn::Halted,
				Either::Right((Ok(granted), _)) => Turn::Granted(Some(granted)),
				Either::Right((Err(_), _)) => Turn::Closed,
			}
		})
	}

	fn word_list(
		&self,
		argv: &[String],
		target: &Target,
		unit_list: Option<&[PathBuf]>,
		place: &CallPlace,
	) -> Vec<Word> {
		let directory = target.directory(self.request);
		let argv_place = ArgvPlace {
			directory,
			root: &place.root,
		};
		let Some(copied_list) = copied_list(self.request, target) else {
			return argv_place
				.word_list(argv, unit_list.or_else(|| target.file_list(self.request)));
		};
		let is_whole = copied_list.iter().all(|file| file.starts_with(directory));
		let folder = if is_whole {
			directory.to_path_buf()
		} else {
			PathBuf::new()
		};
		argv_place.word_list(argv, Some(&[folder]))
	}

	fn write(&self, number: usize, text: String) {
		drop(self.text_map.borrow_mut().insert(number, text));
	}
}
