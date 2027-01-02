use std::fs::{self, Permissions};
use std::os::unix::fs::PermissionsExt as _;
use std::path::PathBuf;
use std::time::Duration;

use app::test_support::sandbox::Sandbox;
use app::{Context, Exit};
use environment::Caller;
use plan::{CheckChoice, PlanOption};
use proc::test_support::scripted_runner::ScriptedRunner;
use setting::Stage;
use ui::OutputOption;
use ui::test_support::captured::captured;
use workspace::{CacheFolder, OpenRequest};

use super::no_git::NoGit;
use crate::{
	CutRule, EngineHost, HookRequest, Output, RunOption, RunRequest, TypedScope, run, run_hook,
};

pub(crate) struct FakeProject {
	pub sandbox: Sandbox,
}

#[derive(Debug, Eq, PartialEq)]
pub(crate) struct Shown {
	pub err: String,
	pub exit: Exit,
	pub out: String,
}

impl FakeProject {
	pub(crate) fn hook(&self, request: &HookRequest) -> Shown {
		self.shown(&ScriptedRunner::default(), &|host, context| {
			run_hook(host, request, &[], OutputOption::default(), context)
		})
	}

	pub(crate) fn new() -> Self {
		let project = Self {
			sandbox: Sandbox::new().unwrap(),
		};
		fs::create_dir_all(project.root()).unwrap();
		project
	}

	pub(crate) fn root(&self) -> PathBuf {
		fs::canonicalize(self.sandbox.dir.path())
			.unwrap()
			.join("work")
	}

	pub(crate) fn run(&self, runner: &ScriptedRunner, request: &RunRequest) -> Shown {
		self.shown(runner, &|host, context| {
			run(host, request, &[], OutputOption::default(), context)
		})
	}

	fn shown(
		&self,
		runner: &ScriptedRunner,
		work: &dyn Fn(&EngineHost<'_>, Context<'_>) -> Exit,
	) -> Shown {
		let top = fs::canonicalize(self.sandbox.dir.path()).unwrap();
		let caller = Caller {
			directory: self.root(),
			variable_map: [
				("HOME".into(), top.clone().into()),
				("PATH".into(), top.join("bin").into()),
			]
			.into(),
			..Caller::default()
		};
		let host = EngineHost {
			cache: &CacheFolder::new(top.join("cache")),
			caller: &caller,
			capture: &NoGit,
			file_limit: None,
			has_terminal: false,
			running: None,
			started: Duration::ZERO,
		};
		let mut console = captured(None);
		let context = Context {
			runner,
			..self.sandbox.context(&mut console.stdio)
		};
		let exit = work(&host, context);
		Shown {
			err: console.err.text().unwrap(),
			exit,
			out: console.out.text().unwrap(),
		}
	}

	pub(crate) fn tool(&self, name: &str) {
		let path = self.root().join("../bin").join(name);
		fs::create_dir_all(path.parent().unwrap()).unwrap();
		fs::write(&path, "").unwrap();
		fs::set_permissions(path, Permissions::from_mode(0o755)).unwrap();
	}

	pub(crate) fn write(&self, name: &str, text: &str) {
		let path = self.root().join(name);
		fs::create_dir_all(path.parent().unwrap()).unwrap();
		fs::write(path, text).unwrap();
	}
}

pub(crate) fn request() -> RunRequest {
	RunRequest {
		fix: false,
		open: OpenRequest::default(),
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
		run: RunOption {
			cut: CutRule::default(),
			job_count: Some(2),
			output: Output::Report,
			timeout: None,
			verbose: false,
		},
		typed: TypedScope::default(),
	}
}
