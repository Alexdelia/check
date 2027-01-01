use std::env;
use std::ffi::{OsStr, OsString};
use std::fs;
use std::iter::once;
use std::os::unix::fs::PermissionsExt as _;
use std::path::{Path, PathBuf};

use assert_cmd::Command;
use serde_json::Value;
use tempfile::TempDir;

const EXECUTABLE: u32 = 0o755;
const PROFILE_FILE: &str = "LLVM_PROFILE_FILE";

pub(crate) const SETTING: &str = "\
preset = [\"merge-conflict\", \"final-newline\"]

[check.word]
command = [\"bash\", \"-c\", \"! grep --line-number forbidden data.txt\"]
input = [\"data.txt\"]
";

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Ended {
	pub code: Option<i32>,
	pub error: String,
	pub output: String,
}

impl Ended {
	pub(crate) fn document(&self) -> Value {
		serde_json::from_str(&self.output).unwrap_or_else(|error| panic!("{error}: {self:?}"))
	}
}

#[derive(Debug)]
pub(crate) struct Project {
	folder: TempDir,
}

impl Project {
	pub(crate) fn bare(file_list: &[(&str, &str)]) -> Self {
		let project = Self {
			folder: tempfile::tempdir().expect("no temporary folder"),
		};
		for name in ["home", "root", "tmp"] {
			fs::create_dir_all(project.folder.path().join(name)).expect("no folder");
		}
		for (name, text) in file_list {
			project.write(name, text);
		}
		project
	}

	pub(crate) fn check(&self, argument_list: &[&str]) -> Ended {
		ended(self.command(&self.root()).args(argument_list))
	}

	pub(crate) fn command(&self, directory: &Path) -> Command {
		self.sandboxed(Command::cargo_bin("check").expect("no binary"), directory)
	}

	pub(crate) fn commit(&self) {
		self.git(&["add", "--all"]);
		self.git(&["commit", "--quiet", "--no-verify", "--message", "change"]);
	}

	pub(crate) fn fake_program(&self, name: &str, text: &str) -> PathBuf {
		let folder = self.outside("fake");
		fs::create_dir_all(&folder).expect("no folder");
		let program = folder.join(name);
		let script = format!("#!{bash}\n{text}", bash = program_on_path("bash").display());
		fs::write(&program, script).expect("not written");
		fs::set_permissions(program, fs::Permissions::from_mode(EXECUTABLE))
			.expect("not executable");
		folder
	}

	pub(crate) fn git(&self, argument_list: &[&str]) {
		let ended = self.git_end(argument_list);
		assert_eq!(ended.code, Some(0_i32), "git {argument_list:?}: {ended:?}");
	}

	pub(crate) fn git_end(&self, argument_list: &[&str]) -> Ended {
		ended(
			self.sandboxed(Command::new("git"), &self.root())
				.args(argument_list),
		)
	}

	pub(crate) fn git_end_with(&self, search_path: &Path, argument_list: &[&str]) -> Ended {
		ended(
			self.sandboxed(Command::new(program_on_path("git")), &self.root())
				.env("PATH", search_path)
				.args(argument_list),
		)
	}

	pub(crate) fn new(file_list: &[(&str, &str)]) -> Self {
		let project = Self::bare(file_list);
		project.git(&["init", "--quiet", "--initial-branch=main"]);
		project.git(&["config", "user.name", "tester"]);
		project.git(&["config", "user.email", "tester@example.invalid"]);
		project.commit();
		project
	}

	pub(crate) fn outside(&self, name: &str) -> PathBuf {
		self.folder.path().join(name)
	}

	pub(crate) fn read(&self, name: &str) -> String {
		fs::read_to_string(self.root().join(name)).expect("no such file")
	}

	pub(crate) fn root(&self) -> PathBuf {
		self.folder.path().join("root")
	}

	pub(crate) fn sample() -> Self {
		Self::new(&[
			("check.toml", SETTING),
			("data.txt", "fine\n"),
			("other.txt", "other\n"),
		])
	}

	pub(crate) fn sandboxed(&self, mut command: Command, directory: &Path) -> Command {
		let home = self.folder.path().join("home");
		let _: &mut Command = command
			.current_dir(directory)
			.env_clear()
			.env("CHECK_CACHE_DIR", self.folder.path().join("cache"))
			.env("GIT_CONFIG_GLOBAL", "/dev/null")
			.env("GIT_CONFIG_NOSYSTEM", "1")
			.env("HOME", home)
			.env("PATH", path_with_check())
			.env("TERM", "dumb")
			.env("TMPDIR", self.folder.path().join("tmp"));
		if let Some(profile) = env::var_os(PROFILE_FILE) {
			let _: &mut Command = command.env(PROFILE_FILE, profile);
		}
		command
	}

	pub(crate) fn without_root(&self, text: &str) -> String {
		text.replace(&*self.folder.path().to_string_lossy(), "")
	}

	pub(crate) fn write(&self, name: &str, text: &str) {
		let path = self.root().join(name);
		fs::create_dir_all(path.parent().expect("no parent")).expect("no folder");
		fs::write(path, text).expect("not written");
	}

	pub(crate) fn write_script(&self, name: &str, text: &str) {
		self.write(name, text);
		fs::set_permissions(
			self.root().join(name),
			fs::Permissions::from_mode(EXECUTABLE),
		)
		.expect("not executable");
	}
}

pub(crate) fn program_on_path(name: &str) -> PathBuf {
	env::split_paths(&env::var_os("PATH").expect("PATH is unset"))
		.map(|folder| folder.join(name))
		.find(|path| path.is_file())
		.unwrap_or_else(|| panic!("{name} is not on PATH"))
}

pub(crate) fn check_program() -> PathBuf {
	Command::cargo_bin("check")
		.expect("no binary")
		.get_program()
		.into()
}

pub(crate) fn ended(command: &mut Command) -> Ended {
	let output = command.output().expect("not started");
	Ended {
		code: output.status.code(),
		error: String::from_utf8_lossy(&output.stderr).into_owned(),
		output: String::from_utf8_lossy(&output.stdout).into_owned(),
	}
}

fn path_with_check() -> OsString {
	let folder = check_program().parent().expect("no folder").to_path_buf();
	let known = env::var_os("PATH").expect("PATH is unset");
	env::join_paths(once(folder).chain(env::split_paths(OsStr::new(&known)))).expect("not a PATH")
}
