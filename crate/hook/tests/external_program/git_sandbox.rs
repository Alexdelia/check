use std::fs;
use std::io;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};

use capture::{Call, Capture, Captured, System};
use hook::HookDirectory;
use tempfile::TempDir;

use crate::program::{program_on_path, write_recorder};

const PROGRAM_LIST: [&str; 4] = ["bash", "cat", "git", "sh"];

pub(crate) struct GitSandbox {
	env_list: Vec<(&'static str, String)>,
	root: TempDir,
}

impl GitSandbox {
	pub(crate) fn call(&self, program: &str, directory: &Path, argument_list: &[&str]) -> Captured {
		self.run(&Call::new(program, directory).argument_list(argument_list.iter().copied()))
			.unwrap()
	}

	pub(crate) fn commit(&self, worktree: &Path) -> Captured {
		self.git(worktree, &["commit", "--allow-empty", "--message=one two"])
	}

	fn create_repository(&self) {
		let repository = self.path("repository");
		drop(self.git_passed(&repository, &["init", "--quiet", "--bare", ".bare"]));
		fs::write(repository.join(".git"), "gitdir: ./.bare\n").unwrap();
		drop(self.git_passed(
			&repository,
			&[
				"worktree", "add", "--quiet", "--orphan", "-b", "main", "main",
			],
		));
	}

	pub(crate) fn env(mut self, name: &'static str, value: &str) -> Self {
		self.env_list.push((name, value.to_owned()));
		self
	}

	pub(crate) fn find(&self, start: &Path) -> HookDirectory {
		HookDirectory::find(self, start).unwrap()
	}

	pub(crate) fn git(&self, directory: &Path, argument_list: &[&str]) -> Captured {
		self.call("git", directory, argument_list)
	}

	pub(crate) fn git_passed(&self, directory: &Path, argument_list: &[&str]) -> String {
		let captured = self.git(directory, argument_list);
		assert!(captured.passed(), "{argument_list:?} {captured:?}");
		captured.text()
	}

	pub(crate) fn install(&self, program: &Path) {
		self.install_with(program, None);
	}

	pub(crate) fn install_with(&self, program: &Path, setting: Option<&Path>) {
		let directory = self.find(&self.worktree());
		drop(directory.install(program, setting).unwrap());
	}

	pub(crate) fn new() -> Self {
		let root = TempDir::new().unwrap();
		let sandbox = Self {
			env_list: Vec::new(),
			root,
		};
		for name in ["bin", "home", "record", "repository"] {
			fs::create_dir_all(sandbox.path(name)).unwrap();
		}
		for name in PROGRAM_LIST {
			symlink(program_on_path(name), sandbox.path("bin").join(name)).unwrap();
		}
		sandbox.create_repository();
		sandbox
	}

	pub(crate) fn path(&self, name: &str) -> PathBuf {
		self.root.path().canonicalize().unwrap().join(name)
	}

	pub(crate) fn put_check_on_path(&self) -> PathBuf {
		let path = self.path("bin/check");
		write_recorder(&path);
		path
	}

	pub(crate) fn record(&self, name: &str) -> Option<String> {
		fs::read_to_string(self.path("record").join(name)).ok()
	}

	pub(crate) fn worktree(&self) -> PathBuf {
		self.path("repository/main")
	}
}

impl Capture for GitSandbox {
	fn run(&self, call: &Call) -> io::Result<Captured> {
		let argv = call.argv();
		let isolated = Call::new(argv[0], call.directory())
			.argument_list(&argv[1..])
			.with_stdin(call.stdin())
			.env_clear()
			.env("CHECK_RECORD", self.path("record"))
			.env("GIT_AUTHOR_EMAIL", "author@example.com")
			.env("GIT_AUTHOR_NAME", "author")
			.env("GIT_CEILING_DIRECTORIES", self.path(""))
			.env("GIT_COMMITTER_EMAIL", "author@example.com")
			.env("GIT_COMMITTER_NAME", "author")
			.env("GIT_CONFIG_COUNT", "2")
			.env("GIT_CONFIG_GLOBAL", "/dev/null")
			.env("GIT_CONFIG_KEY_0", "maintenance.auto")
			.env("GIT_CONFIG_KEY_1", "receive.autogc")
			.env("GIT_CONFIG_NOSYSTEM", "1")
			.env("GIT_CONFIG_VALUE_0", "false")
			.env("GIT_CONFIG_VALUE_1", "false")
			.env("HOME", self.path("home"))
			.env("PATH", self.path("bin"))
			.env("TMPDIR", self.path("home"));
		let scoped = self
			.env_list
			.iter()
			.fold(isolated, |scoped, entry| scoped.env(entry.0, &entry.1));
		System.run(&call.env_list().iter().fold(
			scoped,
			|own, setting| match setting.value.as_ref() {
				Some(value) => own.env(&setting.name, value),
				None => own.env_remove(&setting.name),
			},
		))
	}
}
