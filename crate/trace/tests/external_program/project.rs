use std::env;
use std::ffi::OsString;
use std::fs::{self, File};
use std::io::{self, BufReader};
use std::path::{Path, PathBuf};

use capture::{Call, Capture as _, Captured, System};
use tempfile::TempDir;
use trace::{Place, RecordedInput, Trace, tracer_argument_list};

use crate::program::program_on_path;

const IGNORED_LIST: [&str; 3] = [".git", "home", "ignored"];
const NOTHING: &str = ":";

pub(crate) struct Project {
	_folder: TempDir,
	root: PathBuf,
	shell: PathBuf,
	trace_file: PathBuf,
	tracer: PathBuf,
}

impl Project {
	pub(crate) fn call(&self, program: &Path) -> Call {
		let home = self.root.join("home");
		Call::new(program, &self.root)
			.env_clear()
			.env("GIT_CONFIG_GLOBAL", "/dev/null")
			.env("GIT_CONFIG_NOSYSTEM", "1")
			.env("HOME", &home)
			.env("PATH", env::var_os("PATH").unwrap())
			.env("TMPDIR", &home)
	}

	pub(crate) fn difference(&self, recorded: &RecordedInput) -> Option<String> {
		self.with_place(|place| recorded.difference(place))
			.unwrap()
			.map(|path| path.display().to_string())
	}

	fn new() -> Self {
		let folder = TempDir::new().unwrap();
		let top = folder.path().canonicalize().unwrap();
		let project = Self {
			_folder: folder,
			root: top.join("project"),
			shell: program_on_path("bash"),
			trace_file: top.join("trace"),
			tracer: program_on_path("strace"),
		};
		fs::create_dir_all(project.path("home")).unwrap();
		project
	}

	pub(crate) fn passes(&self, script: &str) -> bool {
		self.run_shell(&["-c", script]).passed()
	}

	pub(crate) fn path(&self, name: &str) -> PathBuf {
		self.root.join(name)
	}

	pub(crate) fn read_trace(&self) -> io::Result<Trace> {
		let file = File::open(&self.trace_file)?;
		Trace::read(BufReader::new(file), &self.root)
	}

	pub(crate) fn recorded(&self, trace: &Trace) -> RecordedInput {
		self.try_recorded(trace).unwrap()
	}

	pub(crate) fn remove(&self, name: &str) {
		fs::remove_file(self.path(name)).unwrap();
	}

	pub(crate) fn run_shell(&self, argument_list: &[&str]) -> Captured {
		System
			.run(&self.call(&self.shell).argument_list(argument_list))
			.unwrap()
	}

	pub(crate) fn shell(&self) -> &Path {
		&self.shell
	}

	pub(crate) fn trace(&self, argument_list: &[&str]) -> Trace {
		let captured = self.traced(argument_list);
		assert!(captured.passed(), "{text}", text = captured.error_text());
		self.read_trace().unwrap()
	}

	pub(crate) fn traced(&self, argument_list: &[&str]) -> Captured {
		System
			.run(
				&self
					.call(&self.tracer)
					.argument_list(self.tracer_argument_list())
					.argument(self.shell.as_os_str())
					.argument_list(argument_list),
			)
			.unwrap()
	}

	pub(crate) fn tracer(&self) -> &Path {
		&self.tracer
	}

	pub(crate) fn tracer_argument_list(&self) -> Vec<OsString> {
		tracer_argument_list(&self.trace_file)
	}

	pub(crate) fn try_recorded(&self, trace: &Trace) -> io::Result<RecordedInput> {
		self.with_place(|place| RecordedInput::new(trace, place))
	}

	fn with_place<Output>(&self, act: impl FnOnce(&Place<'_>) -> Output) -> Output {
		let ignored = |path: &Path| {
			IGNORED_LIST
				.iter()
				.any(|name| path.starts_with(self.path(name)))
		};
		act(&Place {
			fixed: &|_| false,
			ignored: &ignored,
			root: &self.root,
			tracked: &|_| None,
		})
	}

	pub(crate) fn with_tracer() -> Self {
		let project = Self::new();
		let captured = project.traced(&["-c", NOTHING]);
		assert!(captured.passed(), "strace cannot trace here: {captured:?}");
		project
	}

	pub(crate) fn write(&self, name: &str, text: &str) {
		let path = self.path(name);
		fs::create_dir_all(path.parent().unwrap()).unwrap();
		fs::write(path, text).unwrap();
	}
}
