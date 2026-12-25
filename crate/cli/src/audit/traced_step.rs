use std::cell::{Cell, RefCell};
use std::collections::BTreeSet;
use std::ffi::{OsStr, OsString};
use std::fmt::{self, Debug, Formatter};
use std::fs::{File, canonicalize};
use std::io::{self, BufReader};
use std::path::{Component, Path, PathBuf};

use capture::{Call, Capture, LocalFuture, Step, StepEnd, StepRunner, on_thread};
use trace::{Access, Trace, tracer_argument_list};
use tree::Tree;

use super::declared_input::StepRead;

pub(crate) struct TracedStep<'run> {
	pub capture: &'static dyn Capture,
	pub count: Cell<usize>,
	pub error: RefCell<Option<io::Error>>,
	pub read_list: RefCell<Vec<StepRead>>,
	pub root: &'run Path,
	pub trace_folder: &'run Path,
	pub tracer: PathBuf,
	pub tree: &'run Tree,
}

impl Debug for TracedStep<'_> {
	fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
		f.debug_struct("TracedStep")
			.field("count", &self.count)
			.field("root", &self.root)
			.field("tracer", &self.tracer)
			.finish_non_exhaustive()
	}
}

impl StepRunner for TracedStep<'_> {
	fn run<'run>(&'run self, step: Step<'run>) -> LocalFuture<'run, StepEnd> {
		Box::pin(async move {
			let number = self.count.get();
			self.count.set(number.saturating_add(1));
			let output = self.trace_folder.join(number.to_string());
			let traced = self.traced(&step.call, &output);
			let capture = self.capture;
			let ended = on_thread(move || capture.run(&traced)).await.flatten();
			match ended {
				Ok(captured) => {
					match self.read_by(&step.call, &output) {
						Ok(read) => self.read_list.borrow_mut().push(read),
						Err(error) => drop(self.error.borrow_mut().get_or_insert(error)),
					}
					StepEnd::Ran(captured)
				}
				Err(error) => StepEnd::NotStarted(error.to_string()),
			}
		})
	}
}

impl TracedStep<'_> {
	fn in_project(&self, path: &Path) -> Option<PathBuf> {
		let relative = path.strip_prefix(self.root).ok()?;
		self.tree.contains(relative).then(|| relative.to_path_buf())
	}

	fn named_set(&self, call: &Call) -> BTreeSet<PathBuf> {
		call.argv()
			.into_iter()
			.skip(1)
			.filter_map(|word| {
				self.in_project(&plain_path(&call.directory().join(word_path(word))))
			})
			.collect()
	}

	fn read_by(&self, call: &Call, output: &Path) -> io::Result<StepRead> {
		let directory = canonicalize(call.directory())?;
		let trace = Trace::read(BufReader::new(File::open(output)?), &directory)?;
		let read_set = trace
			.access_map
			.iter()
			.filter(|(_, access)| **access == Access::Read)
			.filter_map(|(path, _)| self.in_project(path))
			.collect();
		Ok(StepRead {
			named_set: self.named_set(call),
			read_set,
		})
	}

	fn traced(&self, call: &Call, output: &Path) -> Call {
		let mut argument_list: Vec<OsString> = tracer_argument_list(output);
		argument_list.extend(call.argv().into_iter().map(OsStr::to_owned));
		let base = Call::new(&self.tracer, call.directory())
			.argument_list(argument_list)
			.with_stdin(call.stdin());
		let scoped = if call.inherits_env() {
			base
		} else {
			base.env_clear()
		};
		call.env_list()
			.iter()
			.fold(scoped, |known, entry| match &entry.value {
				Some(value) => known.env(&entry.name, value),
				None => known.env_remove(&entry.name),
			})
	}
}

fn plain_path(path: &Path) -> PathBuf {
	path.components()
		.filter(|component| *component != Component::CurDir)
		.collect()
}

fn word_path(word: &OsStr) -> &Path {
	let text = word.to_str().unwrap_or_default();
	text.strip_prefix('-')
		.and_then(|flag| flag.split_once('='))
		.map_or_else(|| Path::new(word), |(_, value)| Path::new(value))
}
