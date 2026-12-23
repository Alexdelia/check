use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::path::PathBuf;

use capture::{Call, Captured, LocalFuture, Step, StepEnd};

use crate::CommandRequest;
use crate::answer::{Answer, CallEnd};
use crate::argv::{ArgvPlace, Word};
use crate::call_text::call_text;
use crate::reading::read;
use crate::target::Target;
use crate::{breakage, exit_rule};

pub(crate) struct ToolRun<'run> {
	halted: Cell<bool>,
	request: &'run CommandRequest<'run>,
	started: Cell<usize>,
	text_map: RefCell<BTreeMap<usize, String>>,
}

struct Reading {
	end: CallEnd,
	output: String,
	remark: Option<String>,
}

struct StartedCall<'call> {
	folder: PathBuf,
	program: String,
	target: &'call Target,
}

impl Reading {
	const fn silent(end: CallEnd, remark: String) -> Self {
		Self {
			end,
			output: String::new(),
			remark: Some(remark),
		}
	}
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

	fn folder(&self, target: &Target) -> PathBuf {
		self.request
			.root
			.join(target.directory(self.request))
			.components()
			.collect()
	}

	pub(crate) const fn is_halted(&self) -> bool {
		self.halted.get()
	}

	fn label(&self, number: usize) -> String {
		let name = &self.request.check.name;
		if number == 1 {
			name.clone()
		} else {
			format!("{name}.{number}")
		}
	}

	pub(crate) const fn new(request: &'run CommandRequest<'run>) -> Self {
		Self {
			halted: Cell::new(false),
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

	fn ran<'call>(
		&'call self,
		started: &'call StartedCall<'call>,
		captured: &'call Captured,
	) -> LocalFuture<'call, Reading> {
		Box::pin(async move {
			let command = self.request.command;
			let program = &started.program;
			let parsed = match read(
				&command.parser,
				captured,
				self.request.root,
				&started.folder,
			)
			.await
			{
				Ok(parsed) => parsed,
				Err(cause) => {
					let breakage = breakage::unreadable(program, &cause.to_string());
					let remark = breakage.message.clone();
					return Reading::silent(CallEnd::Broken(breakage), remark);
				}
			};
			let end = match (exit_rule::passed(command, captured.code), captured.code) {
				(Some(_), _) if let Some(refusal) = parsed.refusal.as_ref() => {
					CallEnd::Broken(breakage::refused(program, refusal))
				}
				(Some(passed), Some(code)) => CallEnd::Judged(Answer {
					code,
					finding_list: parsed.finding_list,
					passed,
					text: parsed.text.clone(),
				}),
				_ => CallEnd::Broken(breakage::unexpected_end(program, captured, &parsed)),
			};
			Reading {
				end,
				output: parsed.text,
				remark: exit_rule::remark(captured.code),
			}
		})
	}

	fn reading<'call>(
		&'call self,
		started: &'call StartedCall<'call>,
		step_end: StepEnd,
	) -> LocalFuture<'call, Reading> {
		Box::pin(async move {
			match step_end {
				StepEnd::NotStarted(cause) => {
					let breakage = if started.folder.is_dir() {
						breakage::not_started(&started.program, &cause)
					} else {
						let directory = started.target.directory(self.request);
						breakage::no_folder(&started.program, directory)
					};
					let remark = breakage.message.clone();
					Reading::silent(CallEnd::Broken(breakage), remark)
				}
				StepEnd::Ran(captured) => self.ran(started, &captured).await,
				StepEnd::Stopped => Reading::silent(CallEnd::Stopped, "stopped".to_owned()),
				StepEnd::TimedOut(captured) => Reading {
					end: CallEnd::TimedOut,
					remark: Some("timed out".to_owned()),
					..self.ran(started, &captured).await
				},
			}
		})
	}

	pub(crate) fn run<'call>(
		&'call self,
		argv: &'call [String],
		target: Target,
	) -> LocalFuture<'call, (Target, Option<CallEnd>)> {
		Box::pin(async move {
			let permit = if target.takes_permit() {
				self.request.permit.acquire().await.map(Some)
			} else {
				Ok(None)
			};
			if permit.is_err() {
				self.halted.set(true);
				return (target, Some(CallEnd::Stopped));
			}
			if self.is_halted() {
				return (target, None);
			}
			let end = self.started_call(argv, &target).await;
			if !matches!(end, CallEnd::Judged(_)) {
				self.halted.set(true);
			}
			drop(permit);
			(target, Some(end))
		})
	}

	fn started_call<'call>(
		&'call self,
		argv: &'call [String],
		target: &'call Target,
	) -> LocalFuture<'call, CallEnd> {
		Box::pin(async move {
			let number = self.number();
			let folder = self.folder(target);
			let word_list = ArgvPlace {
				directory: target.directory(self.request),
				root: self.request.root,
			}
			.word_list(argv, target.file_list(self.request));
			let call = self.call(&word_list, folder.clone());
			let label = self.label(number);
			let step_end = self.request.step.run(Step::new(&label, call)).await;
			let started = StartedCall {
				folder,
				program: word_list.first().map_or_else(String::new, |word| {
					word.text().to_string_lossy().into_owned()
				}),
				target,
			};
			let reading = self.reading(&started, step_end).await;
			let shown_folder = match target {
				Target::Directory(directory) => Some(directory.as_path()),
				Target::FileList(_) | Target::Project => None,
			};
			let text = call_text(
				&word_list,
				shown_folder,
				&reading.output,
				reading.remark.as_deref(),
			);
			drop(self.text_map.borrow_mut().insert(number, text));
			reading.end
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
}
