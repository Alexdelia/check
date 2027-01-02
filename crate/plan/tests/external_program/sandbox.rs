use std::collections::BTreeMap;
use std::env;
use std::fs::{self, Permissions};
use std::iter;
use std::os::unix::fs::PermissionsExt as _;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use capture::{Call, Capture as _};
use clock::ManualClock;
use environment::Caller;
use jiff::Timestamp;
use once::{Key, Store};
use plan::{
	CheckChoice, Plan, PlanOption, PlanRequest, PlanState, RecordedOutcome, RecordedRun, plan,
};
use setting::Stage;
use tempfile::TempDir;
use trace::Trace;
use verdict::{Subject, VerdictStore};
use workspace::{CacheFolder, Host, OpenRequest, Opening, STORE_FOLDER, Target, Workspace, open};

use crate::isolated_capture::IsolatedCapture;

const NOW: Timestamp = Timestamp::constant(1_700_000_000, 0);

pub(crate) struct Sandbox {
	pub caller: Caller,
	pub capture: &'static IsolatedCapture,
	pub folder: Arc<TempDir>,
	pub option: PlanOption,
	pub root: PathBuf,
	pub store: VerdictStore,
	pub target: Target,
}

impl Sandbox {
	pub(crate) fn commit(&self, message: &str) {
		self.git(&["add", "--all"]);
		self.git(&["commit", "--quiet", "--allow-empty", "--message", message]);
	}

	pub(crate) fn git(&self, argument_list: &[&str]) {
		let captured = self
			.capture
			.run(
				&Call::new("git", &self.root)
					.argument_list(["-c", "maintenance.auto=false"])
					.argument_list(argument_list.iter().copied()),
			)
			.unwrap();
		assert!(captured.passed(), "{error}", error = captured.error_text());
	}

	pub(crate) fn in_worktree(&self, name: &str) -> Self {
		let root = self.path(name);
		self.git(&[
			"worktree",
			"add",
			"--quiet",
			"--detach",
			root.to_str().unwrap(),
		]);
		Self {
			caller: Caller {
				directory: root.clone(),
				variable_map: self.caller.variable_map.clone(),
				..Caller::default()
			},
			capture: self.capture,
			folder: Arc::clone(&self.folder),
			option: self.option.clone(),
			root,
			store: self.store.clone(),
			target: Target::Worktree,
		}
	}

	pub(crate) fn new(setting: &str, file_list: &[(&str, &str)]) -> Self {
		Self::new_below("work", setting, file_list)
	}

	pub(crate) fn new_below(place: &str, setting: &str, file_list: &[(&str, &str)]) -> Self {
		let sandbox = Self::without_git_in(place);
		sandbox.git(&["init", "--quiet", "--initial-branch=main"]);
		sandbox.write("check.toml", setting);
		for (name, text) in file_list {
			sandbox.write(name, text);
		}
		sandbox.program("tool", "1");
		sandbox.commit("first");
		sandbox.git(&["switch", "--quiet", "--create", "topic"]);
		sandbox
	}

	pub(crate) fn outcome(&self) -> Vec<String> {
		self.plan()
			.check_list
			.iter()
			.map(|planned| {
				let name = &planned.check.name;
				match &planned.state {
					PlanState::Blocked(block) => format!("{name} blocked {block:?}"),
					PlanState::Ready(ready) => {
						let run: Vec<String> = ready
							.run_list
							.iter()
							.map(|unit| subject_text(&unit.subject))
							.collect();
						format!(
							"{name} passed {passed} run [{run}]",
							passed = ready.passed_list.len(),
							run = run.join(" ")
						)
					}
					PlanState::Skipped(reason) => format!("{name} {reason:?}"),
				}
			})
			.collect()
	}

	pub(crate) fn pass(&self) {
		let workspace = self.workspace(self.target.clone());
		for planned in &self.plan_of(&workspace).check_list {
			if let PlanState::Ready(ready) = &planned.state {
				let key_list: Vec<Key> = ready.run_list.iter().map(|unit| unit.key).collect();
				self.store
					.memory(&ready.identity, ready.age_limit)
					.unwrap()
					.keep_pass(&key_list, NOW)
					.unwrap();
				if planned.check.recorded {
					drop(
						planned
							.keep_recorded(&RecordedRun {
								counts_whole_tree: planned.check.counted.is_none(),
								now: NOW,
								outcome: RecordedOutcome::Passed,
								run_folder_list: &[],
								started: Timestamp::constant(4_000_000_000, 0),
								store: &self.store,
								trace: &Trace::default(),
								view: &workspace.view(),
							})
							.unwrap(),
					);
				}
			}
		}
	}

	pub(crate) fn path(&self, name: &str) -> PathBuf {
		fs::canonicalize(self.folder.path()).unwrap().join(name)
	}

	pub(crate) fn plan(&self) -> Plan {
		self.plan_of(&self.workspace(self.target.clone()))
	}

	pub(crate) fn plan_of(&self, workspace: &Workspace) -> Plan {
		plan(&PlanRequest {
			caller: &self.caller,
			capture: self.capture,
			now: NOW,
			option: &self.option,
			store: &self.store,
			workspace,
		})
		.unwrap()
	}

	pub(crate) fn program(&self, name: &str, text: &str) {
		let path = self.path("bin").join(name);
		fs::create_dir_all(path.parent().unwrap()).unwrap();
		fs::write(&path, text).unwrap();
		fs::set_permissions(path, Permissions::from_mode(0o755)).unwrap();
	}

	pub(crate) fn without_git() -> Self {
		Self::without_git_in("work")
	}

	fn without_git_in(place: &str) -> Self {
		let folder = Arc::new(TempDir::new().unwrap());
		let real = fs::canonicalize(folder.path()).unwrap();
		let root = real.join(place);
		fs::create_dir_all(&root).unwrap();
		let search_path = env::join_paths(
			iter::once(real.join("bin")).chain(env::split_paths(&env::var_os("PATH").unwrap())),
		)
		.unwrap();
		let store = Store::open_with_clock(&real.join("verdict"), Arc::new(ManualClock::at(NOW)));
		Self {
			caller: Caller {
				directory: root.clone(),
				variable_map: BTreeMap::from([
					("HOME".into(), real.clone().into()),
					("PATH".into(), search_path),
				]),
				..Caller::default()
			},
			capture: Box::leak(Box::new(IsolatedCapture { home: real })),
			folder,
			option: PlanOption {
				choice: CheckChoice::Every,
				force: false,
				full: false,
				name_list: Vec::new(),
				offline: false,
				path_list: Vec::new(),
				skip_list: Vec::new(),
				stage: Stage::Push,
			},
			root,
			store: VerdictStore::new(store),
			target: Target::Worktree,
		}
	}

	pub(crate) fn workspace(&self, target: Target) -> Workspace {
		let opening = open(
			&Host {
				cache: CacheFolder::new(self.path("cache")),
				caller: &self.caller,
				capture: self.capture,
				has_terminal: false,
				notice: &|text| panic!("{text}"),
				pause: &|| Ok(()),
				running: None,
				shell_built_after: None,
				store: Path::new(STORE_FOLDER),
			},
			&OpenRequest {
				target,
				..OpenRequest::default()
			},
		);
		match opening.unwrap() {
			Opening::Pinned(pinned) => {
				panic!("pinned to {program}", program = pinned.program.display())
			}
			Opening::Ready(workspace) => *workspace,
		}
	}

	pub(crate) fn write(&self, name: &str, text: &str) {
		let path = self.root.join(name);
		fs::create_dir_all(path.parent().unwrap()).unwrap();
		fs::write(path, text).unwrap();
	}
}

fn subject_text(subject: &Subject) -> String {
	match subject {
		Subject::Directory(path) | Subject::File(path) => shown(path),
		Subject::Project => "project".to_owned(),
	}
}

fn shown(path: &Path) -> String {
	path.display().to_string()
}
