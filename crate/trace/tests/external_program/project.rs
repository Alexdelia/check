use std::env;
use std::ffi::OsString;
use std::fs::{self, File};
use std::io::{self, BufReader};
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, UNIX_EPOCH};

use capture::{Call, Capture as _, Captured, System};
use launcher::launcher_argument_list;
use tempfile::TempDir;
use trace::{
	Access, Journal, KEPT_FILE_COUNT, Place, ProjectRoot, RecordedInput, Report, Role, StampTable,
	Supervised, Supervisor, Trace, changed_input, tracer_argument_list, used_list,
};

use crate::program::{launcher, program_on_path};

const EXCLUDE_FILE: &str = "info/exclude";
const IGNORED_LIST: [&str; 3] = [".git", "home", "ignored"];
const MUCH_LATER: Duration = Duration::from_secs(4_000_000_000);
const NOTHING: &str = ":";

pub(crate) struct Project {
	_folder: TempDir,
	journal: Mutex<Journal>,
	report: Mutex<Option<Report>>,
	root: PathBuf,
	shell: PathBuf,
	supervisor: Option<Supervisor>,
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

	pub(crate) fn changed_input(&self, trace: &Trace) -> Option<PathBuf> {
		self.with_place(|place| changed_input(trace, place))
	}

	pub(crate) fn difference(&self, recorded: &RecordedInput) -> Option<String> {
		self.with_place(|place| recorded.difference(place))
			.unwrap()
			.map(|path| path.display().to_string())
	}

	pub(crate) fn expect(&self) -> Supervised {
		let journal = Journal::default();
		let supervised = self.supervisor().expect(&journal);
		*self.journal.lock().unwrap() = journal;
		supervised
	}

	pub(crate) fn link(&self, target: &str, name: &str) {
		let path = self.path(name);
		let _: Option<()> = fs::remove_file(&path).ok();
		symlink(target, path).unwrap();
	}

	pub(crate) fn moved_list(&self, trace: &Trace) -> Vec<String> {
		let later = UNIX_EPOCH.checked_add(MUCH_LATER).unwrap();
		let used_list = self.with_place(|place| used_list(trace, later, place));
		let inside =
			|path: PathBuf| Some(path.strip_prefix(&self.root).ok()?.display().to_string());
		StampTable::default()
			.moved_list(&used_list, 1)
			.into_iter()
			.filter_map(inside)
			.collect()
	}

	fn new() -> Self {
		let folder = TempDir::new().unwrap();
		let top = folder.path().canonicalize().unwrap();
		let project = Self {
			_folder: folder,
			journal: Mutex::new(Journal::default()),
			report: Mutex::new(None),
			root: top.join("project"),
			shell: program_on_path("bash"),
			supervisor: None,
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
		if self.supervisor.is_some() {
			return self
				.report()
				.trace
				.map(|()| self.watched_trace())
				.map_err(io::Error::other);
		}
		let file = File::open(&self.trace_file)?;
		Trace::read(BufReader::new(file), &self.root)
	}

	pub(crate) fn recorded(&self, trace: &Trace) -> RecordedInput {
		self.try_recorded(trace).unwrap()
	}

	pub(crate) fn remove(&self, name: &str) {
		fs::remove_file(self.path(name)).unwrap();
	}

	pub(crate) fn report(&self) -> Report {
		self.report.lock().unwrap().take().unwrap()
	}

	pub(crate) fn run_shell(&self, argument_list: &[&str]) -> Captured {
		System
			.run(&self.call(&self.shell).argument_list(argument_list))
			.unwrap()
	}

	pub(crate) fn run_supervised(
		&self,
		mut supervised: Supervised,
		outer_list: &[OsString],
		program: &Path,
		argument_list: &[&str],
	) -> Captured {
		let mut word_list = outer_list.to_vec();
		word_list.push(launcher().into_os_string());
		word_list.extend(launcher_argument_list(supervised.word_list()));
		let call = self
			.call(Path::new(&word_list[0]))
			.argument_list(&word_list[1..])
			.argument(program.as_os_str())
			.argument_list(argument_list);
		let captured = System.run(&call).unwrap();
		let _left: Vec<u32> = supervised.left_after_the_command();
		*self.report.lock().unwrap() = Some(supervised.report());
		captured
	}

	pub(crate) fn shell(&self) -> &Path {
		&self.shell
	}

	pub(crate) fn stop_watching(&mut self) {
		self.supervisor = None;
	}

	pub(crate) fn supervisor(&self) -> &Supervisor {
		self.supervisor.as_ref().unwrap()
	}

	pub(crate) fn top(&self) -> &Path {
		self.root.parent().unwrap()
	}

	pub(crate) fn trace(&self, argument_list: &[&str]) -> Trace {
		let captured = self.traced(argument_list);
		assert!(captured.passed(), "{text}", text = captured.error_text());
		self.read_trace().unwrap()
	}

	pub(crate) fn traced(&self, argument_list: &[&str]) -> Captured {
		if self.supervisor.is_some() {
			return self.watched(argument_list);
		}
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

	pub(crate) fn watched(&self, argument_list: &[&str]) -> Captured {
		self.watched_program(&self.shell, argument_list)
	}

	pub(crate) fn watched_as<Expect>(
		&self,
		expect: Expect,
		program: &Path,
		argument_list: &[&str],
	) -> (Captured, Report)
	where
		Expect: FnOnce(&Supervisor, &Journal) -> Supervised,
	{
		let journal = Journal::default();
		let supervised = expect(self.supervisor(), &journal);
		*self.journal.lock().unwrap() = journal;
		let captured = self.run_supervised(supervised, &[], program, argument_list);
		(captured, self.report())
	}

	pub(crate) fn watched_program(&self, program: &Path, argument_list: &[&str]) -> Captured {
		self.watched_under(&[], program, argument_list)
	}

	pub(crate) fn watched_trace(&self) -> Trace {
		self.journal.lock().unwrap().take_trace()
	}

	pub(crate) fn watched_under(
		&self,
		outer_list: &[OsString],
		program: &Path,
		argument_list: &[&str],
	) -> Captured {
		self.run_supervised(self.expect(), outer_list, program, argument_list)
	}

	pub(crate) fn with_each_tracer() -> [Self; 2] {
		[Self::with_tracer(), Self::with_supervisor()]
	}

	fn with_place<Output>(&self, act: impl FnOnce(&Place<'_>) -> Output) -> Output {
		let ignored = |path: &Path| {
			IGNORED_LIST
				.iter()
				.any(|name| path.starts_with(self.path(name)))
		};
		let root = ProjectRoot::new(&self.root);
		let role = |path: &Path, _: Access| {
			let name = root.name(path);
			if ignored(path) && !name.ends_with(EXCLUDE_FILE) {
				Role::Never
			} else if name.is_relative() {
				Role::Tree {
					id: None,
					path: name,
				}
			} else {
				Role::Environment(name)
			}
		};
		let table = StampTable::default();
		act(&Place::new(&self.root, &role, &|path, metadata| {
			table.content(path, metadata)
		}))
	}

	pub(crate) fn with_supervisor() -> Self {
		let mut project = Self::new();
		let folder = project.root.with_file_name("meeting");
		fs::create_dir_all(&folder).unwrap();
		project.supervisor = Some(Supervisor::open(&folder, KEPT_FILE_COUNT).unwrap());
		project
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
