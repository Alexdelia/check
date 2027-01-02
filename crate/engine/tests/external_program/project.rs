use std::env;
use std::ffi::{OsStr, OsString};
use std::fs::{self, Permissions};
use std::iter;
use std::os::unix::fs::{MetadataExt as _, PermissionsExt as _};
use std::path::{Path, PathBuf};

use capture::{Call, Capture as _, Captured, System};
use launcher::launcher_argument_list;
use serde_json::Value;
use tempfile::TempDir;

use crate::outer::Outer;
use crate::settled_file::settle;
use crate::shown::masked;

pub(crate) struct Project {
	folder: TempDir,
	outer: Option<Outer>,
	root: PathBuf,
	variable_list: Vec<(OsString, OsString)>,
}

impl Project {
	pub(crate) fn blob(&self, name: &str) -> String {
		String::from_utf8(self.run("git", &["show", name]).stdout).unwrap()
	}

	pub(crate) fn call(&self, argument_list: &[&str]) -> Call {
		settle(
			&[&self.path("bin"), &self.path(""), &self.root],
			&self.path("tmp/probe"),
		);
		let program = engine_program();
		let base = self.environment(Call::new(&program, &self.root));
		let call = match &self.outer {
			Some(outer) => base
				.argument_list(launcher_argument_list(&outer.word_list()))
				.argument(&program),
			None => base,
		};
		call.argument_list(argument_list)
	}

	pub(crate) fn check(&self, argument_list: &[&str]) -> Captured {
		System.run(&self.call(argument_list)).unwrap()
	}

	pub(crate) fn code(&self, argument_list: &[&str]) -> i32 {
		self.check(argument_list).code.unwrap()
	}

	pub(crate) fn commit(&self, message: &str) {
		self.git(&["add", "--all"]);
		self.git(&["commit", "--quiet", "--allow-empty", "--message", message]);
	}

	pub(crate) fn document(&self, argument_list: &[&str]) -> Value {
		let captured = self.check(argument_list);
		serde_json::from_slice(&captured.stdout).unwrap_or_else(|error| {
			panic!(
				"{error}: {out} {err}",
				err = captured.error_text(),
				out = captured.text()
			)
		})
	}

	fn environment(&self, call: Call) -> Call {
		self.variable_list
			.iter()
			.fold(call.env_clear(), |known, (name, value)| {
				known.env(name, value)
			})
	}

	pub(crate) fn fifo(&self, name: &str) -> PathBuf {
		let path = self.path(name);
		drop(self.run("mkfifo", &[path.to_str().unwrap()]));
		path
	}

	pub(crate) fn git(&self, argument_list: &[&str]) {
		drop(self.run("git", argument_list));
	}

	pub(crate) fn line_count(&self, name: &str) -> usize {
		fs::read_to_string(self.path(name))
			.unwrap_or_default()
			.lines()
			.count()
	}

	pub(crate) fn log_folder(&self) -> PathBuf {
		self.path(&format!("tmp/check-{uid}/log", uid = self.uid()))
	}

	pub(crate) fn masked(&self, captured: &Captured) -> String {
		masked(&self.path(""), self.uid(), captured)
	}

	pub(crate) fn new(setting: &str) -> Self {
		Self::new_in(env::temp_dir(), setting)
	}

	pub(crate) fn new_in(parent: impl AsRef<Path>, setting: &str) -> Self {
		let folder = TempDir::new_in(parent).unwrap();
		let real = fs::canonicalize(folder.path()).unwrap();
		let root = real.join("work");
		for name in ["bin", "tmp", "work"] {
			fs::create_dir_all(real.join(name)).unwrap();
		}
		let search_path = env::join_paths(
			iter::once(real.join("bin")).chain(env::split_paths(&env::var_os("PATH").unwrap())),
		)
		.unwrap();
		let variable_list = [
			("CHECK_CACHE_DIR", real.join("cache").into_os_string()),
			("CLAUDECODE", "1".into()),
			("GIT_AUTHOR_EMAIL", "a@b".into()),
			("GIT_AUTHOR_NAME", "a".into()),
			("GIT_COMMITTER_EMAIL", "a@b".into()),
			("GIT_COMMITTER_NAME", "a".into()),
			("GIT_CONFIG_GLOBAL", "/dev/null".into()),
			("GIT_CONFIG_NOSYSTEM", "1".into()),
			("HOME", real.clone().into()),
			("PATH", search_path),
			("TMPDIR", real.join("tmp").into_os_string()),
		]
		.map(|(name, value)| (name.into(), value))
		.to_vec();
		let project = Self {
			folder,
			outer: None,
			root,
			variable_list,
		};
		project.git(&["init", "--quiet", "--initial-branch=main"]);
		project.write("check.toml", setting);
		project.commit("first");
		project.git(&["switch", "--quiet", "--create", "topic"]);
		project
	}

	pub(crate) fn path(&self, name: &str) -> PathBuf {
		fs::canonicalize(self.folder.path()).unwrap().join(name)
	}

	pub(crate) fn root(&self) -> &Path {
		&self.root
	}

	pub(crate) fn run(&self, program: &str, argument_list: &[&str]) -> Captured {
		let call = self
			.environment(Call::new(program, &self.root))
			.argument_list(argument_list);
		let captured = System.run(&call).unwrap();
		assert!(
			captured.passed(),
			"{program} {argument_list:?}: {error}",
			error = captured.error_text()
		);
		captured
	}

	pub(crate) fn set(&mut self, name: &str, value: impl AsRef<OsStr>) {
		self.variable_list
			.push((name.into(), value.as_ref().to_os_string()));
	}

	pub(crate) fn shown(&self, argument_list: &[&str]) -> String {
		let captured = self.check(argument_list);
		self.masked(&captured)
	}

	pub(crate) fn tool(&self, name: &str, body: &str) {
		let path = self.path("bin").join(name);
		let draft = path.with_extension("draft");
		let folder = self.path("").display().to_string();
		fs::write(
			&draft,
			format!(
				"#!{bash}\ntop={folder}\n{body}\n",
				bash = program_on_path("bash").display()
			),
		)
		.unwrap();
		fs::set_permissions(&draft, Permissions::from_mode(0o755)).unwrap();
		fs::rename(draft, path).unwrap();
	}

	pub(crate) fn trace_each_run(&mut self) {
		self.outer = Some(Outer::new().unwrap());
	}

	pub(crate) fn trace_no_run(&mut self) {
		self.outer = None;
	}

	pub(crate) fn uid(&self) -> u32 {
		fs::metadata(self.folder.path()).unwrap().uid()
	}

	pub(crate) fn write(&self, name: &str, text: &str) {
		let path = self.root.join(name);
		fs::create_dir_all(path.parent().unwrap()).unwrap();
		fs::write(path, text).unwrap();
	}
}

pub(crate) fn engine_program() -> PathBuf {
	let test = env::current_exe().unwrap();
	test.ancestors()
		.map(|folder| folder.join("examples").join("engine_process"))
		.find(|path| path.is_file())
		.unwrap()
}

pub(crate) fn program_on_path(name: &str) -> PathBuf {
	env::split_paths(&env::var_os("PATH").unwrap())
		.map(|folder| folder.join(name))
		.find(|path| path.is_file())
		.unwrap()
}
