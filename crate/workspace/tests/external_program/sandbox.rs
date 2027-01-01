use std::cell::RefCell;
use std::collections::BTreeMap;
use std::env;
use std::ffi::OsString;
use std::fs::{self, Permissions};
use std::iter::once;
use std::os::unix::fs::PermissionsExt as _;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use capture::test_support::environment_program;
use capture::{Call, Capture as _, Captured};
use environment::Caller;
use tempfile::TempDir;
use tree::Snapshot;
use workspace::{
	BaseRule, CacheFolder, Host, OpenError, OpenRequest, Opening, SettingRequest, ShellState,
	Target, Workspace, open,
};

use crate::isolated_capture::IsolatedCapture;

pub(crate) const PLAIN: &str = "[check.a]\ncommand = [\"true\"]\n";
pub(crate) const SHELL: &str = "[shell]\nnix = true\n\n[check.a]\ncommand = [\"true\"]\n";

const NIX: &str = r#"
while [ "$1" != --command ]; do
	[ "$1" = --profile ] && : >"$2"
	shift
done
shift
exec "$@"
"#;

pub(crate) struct Sandbox {
	pub caller: Caller,
	pub capture: &'static IsolatedCapture,
	pub folder: TempDir,
	pub has_terminal: bool,
	pub held_list: RefCell<Vec<Snapshot>>,
	pub notice_list: RefCell<Vec<String>>,
	pub root: PathBuf,
	pub running: Option<PathBuf>,
	pub shell_built_after: Option<SystemTime>,
}

impl Sandbox {
	pub(crate) fn commit(&self, message: &str) {
		self.run(&["add", "--all"]);
		self.run(&["commit", "--quiet", "--allow-empty", "--message", message]);
	}

	pub(crate) fn error(&self, request: &OpenRequest) -> OpenError {
		self.open(request).unwrap_err()
	}

	pub(crate) fn git(&self, argument_list: &[&str]) -> String {
		self.git_in(&self.root, argument_list)
	}

	pub(crate) fn git_in(&self, directory: &Path, argument_list: &[&str]) -> String {
		let captured = self.git_try(directory, argument_list);
		assert!(
			captured.passed(),
			"git {argument_list:?}: {error}",
			error = captured.error_text()
		);
		captured.text()
	}

	pub(crate) fn git_try(&self, directory: &Path, argument_list: &[&str]) -> Captured {
		self.capture
			.run(
				&Call::new("git", directory)
					.argument_list(["-c", "maintenance.auto=false"])
					.argument_list(argument_list.iter().copied()),
			)
			.unwrap()
	}

	pub(crate) fn host(&self) -> CacheFolder {
		CacheFolder::new(self.path("cache"))
	}

	pub(crate) fn new() -> Self {
		let sandbox = Self::without_git();
		sandbox.run(&["init", "--quiet", "--initial-branch=main"]);
		sandbox
	}

	pub(crate) fn nix(&self, behavior: &str) {
		let folder = self.path("bin");
		fs::create_dir_all(&folder).unwrap();
		let search_path = env::var("PATH").unwrap();
		let bash = env::split_paths(&search_path)
			.map(|entry| entry.join("bash"))
			.find(|path| path.is_file())
			.unwrap();
		let program = folder.join("nix");
		let draft = folder.join("nix.draft");
		fs::write(
			&draft,
			format!(
				"#!{bash}\nexport PATH='{search_path}'\necho \"$PWD\" >>'{log}'\n{behavior}\n{NIX}",
				bash = bash.display(),
				log = self.path("nix.log").display(),
			),
		)
		.unwrap();
		fs::set_permissions(&draft, Permissions::from_mode(0o755)).unwrap();
		fs::rename(draft, program).unwrap();
	}

	pub(crate) fn nix_folder_list(&self) -> Vec<PathBuf> {
		fs::read_to_string(self.path("nix.log"))
			.unwrap_or_default()
			.lines()
			.map(PathBuf::from)
			.collect()
	}

	pub(crate) fn open(&self, request: &OpenRequest) -> Result<Opening, OpenError> {
		self.with_host(|host| open(host, request))
	}

	pub(crate) fn path(&self, name: &str) -> PathBuf {
		fs::canonicalize(self.folder.path()).unwrap().join(name)
	}

	pub(crate) fn ready(&self, request: &OpenRequest) -> Workspace {
		match self.open(request).unwrap() {
			Opening::Pinned(pinned) => {
				panic!("pinned to {program}", program = pinned.program.display())
			}
			Opening::Ready(workspace) => *workspace,
		}
	}

	pub(crate) fn run(&self, argument_list: &[&str]) {
		drop(self.git(argument_list));
	}

	pub(crate) fn set(&mut self, name: &str, value: impl Into<OsString>) {
		drop(self.caller.variable_map.insert(name.into(), value.into()));
	}

	pub(crate) fn with_host<Output>(&self, work: impl FnOnce(&Host<'_>) -> Output) -> Output {
		work(&Host {
			cache: self.host(),
			caller: &self.caller,
			capture: self.capture,
			has_terminal: self.has_terminal,
			notice: &|text| self.notice_list.borrow_mut().push(text.to_owned()),
			pause: &|| {
				drop(self.held_list.borrow_mut().pop());
				Ok(())
			},
			running: self.running.clone(),
			shell_built_after: self.shell_built_after,
			store: &self.path("store"),
		})
	}

	pub(crate) fn with_shell(behavior: &str) -> Self {
		let sandbox = Self::new();
		sandbox.write("check.toml", SHELL);
		sandbox.write("flake.nix", "{ }\n");
		sandbox.write("flake.lock", "{}\n");
		sandbox.commit("first");
		sandbox.nix(behavior);
		sandbox
	}

	pub(crate) fn without_git() -> Self {
		let folder = TempDir::new().unwrap();
		let real = fs::canonicalize(folder.path()).unwrap();
		let root = real.join("work");
		fs::create_dir_all(&root).unwrap();
		let search_path = env::join_paths(
			once(real.join("bin")).chain(env::split_paths(&env::var_os("PATH").unwrap())),
		)
		.unwrap();
		let running =
			environment_program(&real.join("running"), &env::var_os("PATH").unwrap()).unwrap();
		Self {
			caller: Caller {
				directory: root.clone(),
				variable_map: BTreeMap::from([
					("HOME".into(), real.clone().into()),
					("PATH".into(), search_path),
				]),
				..Caller::default()
			},
			capture: Box::leak(Box::new(IsolatedCapture::new(real))),
			folder,
			has_terminal: false,
			held_list: RefCell::default(),
			notice_list: RefCell::default(),
			root,
			running: Some(running),
			shell_built_after: None,
		}
	}

	pub(crate) fn write(&self, name: &str, text: &str) {
		let path = self.root.join(name);
		fs::create_dir_all(path.parent().unwrap()).unwrap();
		fs::write(path, text).unwrap();
	}
}

pub(crate) fn based(base: BaseRule) -> OpenRequest {
	OpenRequest {
		base,
		..OpenRequest::default()
	}
}

pub(crate) fn name_list(workspace: &Workspace) -> Vec<&str> {
	workspace
		.project
		.check_list
		.iter()
		.map(|check| check.name.as_str())
		.collect()
}

pub(crate) fn hooked(typed: Option<&str>, target: Target) -> OpenRequest {
	OpenRequest {
		setting: SettingRequest {
			is_hook: true,
			typed: typed.map(PathBuf::from),
			variable: None,
		},
		target,
		..OpenRequest::default()
	}
}

pub(crate) fn staged() -> OpenRequest {
	targeted(Target::Index(None))
}

pub(crate) fn targeted(target: Target) -> OpenRequest {
	OpenRequest {
		target,
		..OpenRequest::default()
	}
}

pub(crate) fn typed(path: impl Into<PathBuf>, target: Target) -> OpenRequest {
	OpenRequest {
		setting: SettingRequest {
			typed: Some(path.into()),
			..SettingRequest::default()
		},
		target,
		..OpenRequest::default()
	}
}

pub(crate) fn variable(workspace: &Workspace, name: &str) -> Option<String> {
	match &workspace.shell {
		ShellState::Ready(env) => env
			.variable_map
			.get(&OsString::from(name))
			.map(|value| value.to_str().unwrap().to_owned()),
		ShellState::Failed(error) => panic!("{error}: {output}", output = error.output),
		ShellState::Absent(_) | ShellState::None => None,
	}
}

pub(crate) fn worktree() -> OpenRequest {
	OpenRequest::default()
}
