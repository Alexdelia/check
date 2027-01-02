use std::ffi::OsString;
use std::path::PathBuf;
use std::sync::Arc;

use app::{Context, Exit};
use clock::Clock;
use environment::MESSAGE_FILE_VARIABLE;
use hook::{GUARD_VARIABLE, HookEvent};
use plan::{CheckChoice, PlanOption};
use setting::Stage;
use ui::OutputOption;
use workspace::{BaseRule, OpenRequest, SettingRequest, Target};

use crate::fix_pass::RepairRule;
use crate::kept_hook::KeptHook;
use crate::push_run::PushRun;
use crate::ref_name::RefName;
use crate::run::Start;
use crate::run_error::RunError;
use crate::{EngineHost, Output, RunOption, RunRequest, TypedScope};

const INDEX_VARIABLE: &str = "GIT_INDEX_FILE";
const PARTIAL_INDEX_PREFIX: &str = "next-index-";
const SKIP_VARIABLE: &str = "CHECK_SKIP";

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct HookRequest {
	pub argument_list: Vec<OsString>,
	pub event: HookEvent,
	pub setting: SettingRequest,
	pub stdin: Vec<u8>,
}

pub(crate) struct HookRun<'run> {
	pub argument_list: &'run [OsString],
	pub clock: &'run Arc<dyn Clock>,
	pub host: &'run EngineHost<'run>,
	pub option: OutputOption,
	pub request: &'run HookRequest,
}

impl HookRun<'_> {
	fn index_file(&self) -> Option<PathBuf> {
		self.host
			.caller
			.variable(INDEX_VARIABLE)
			.filter(|value| !value.is_empty())
			.map(|value| self.host.caller.directory.join(value))
	}

	fn index_repair(&self, index_file: Option<&PathBuf>) -> RepairRule {
		let is_partial = index_file
			.and_then(|path| path.file_name())
			.is_some_and(|name| name.to_string_lossy().starts_with(PARTIAL_INDEX_PREFIX));
		if is_partial || self.request.event == HookEvent::PreMergeCommit {
			RepairRule::Never
		} else {
			RepairRule::Index(index_file.cloned())
		}
	}

	fn index_run(&self, context: &mut Context<'_>) -> Exit {
		let index_file = self.index_file();
		let repair = self.index_repair(index_file.as_ref());
		let open = self.open_request(BaseRule::Head, Target::Index(index_file));
		let request = self.run_request(open, Stage::Commit);
		Start {
			guards_index: true,
			protects_branch: self.request.event == HookEvent::PreCommit,
			..self.start(&request, repair)
		}
		.run(context)
	}

	fn is_set(&self, variable: &str) -> bool {
		self.host
			.caller
			.variable(variable)
			.is_some_and(|value| !value.is_empty())
	}

	fn message_run(&self, context: &mut Context<'_>) -> Exit {
		let Some(path) = self.request.argument_list.first() else {
			let error = RunError::usage(
				"commit-msg needs the message file",
				"check hook run commit-msg .git/COMMIT_EDITMSG",
			);
			return self.refused(context, &error);
		};
		let message = self.host.caller.directory.join(path);
		let mut caller = self.host.caller.clone();
		drop(
			caller
				.variable_map
				.insert(MESSAGE_FILE_VARIABLE.into(), path.clone()),
		);
		let open = self.open_request(BaseRule::Head, Target::Message(message));
		let request = self.run_request(open, Stage::Message);
		Start {
			host: &EngineHost {
				caller: &caller,
				..*self.host
			},
			..self.start(&request, RepairRule::Never)
		}
		.run(context)
	}

	pub(crate) fn open_request(&self, base: BaseRule, target: Target) -> OpenRequest {
		OpenRequest {
			base,
			is_forced: false,
			is_full: false,
			setting: SettingRequest {
				is_hook: true,
				..self.request.setting.clone()
			},
			target,
		}
	}

	pub(crate) fn refused(&self, context: &mut Context<'_>, error: &RunError) -> Exit {
		let open = self.open_request(BaseRule::Head, Target::Worktree);
		let request = self.run_request(open, Stage::Commit);
		self.start(&request, RepairRule::Never)
			.refused(context, error)
	}

	fn run(&self, context: &mut Context<'_>) -> Exit {
		if self.is_set(GUARD_VARIABLE) {
			let text = "check: not run again inside a check\n";
			let _: Option<()> = context.stdio.machine().err(text).ok();
			return Exit::Ok;
		}
		let kept = KeptHook {
			host: self.host,
			request: self.request,
		};
		match kept.ended(context) {
			Err(error) => return self.refused(context, &error),
			Ok(Exit::Ok) => {}
			Ok(exit) => return exit,
		}
		match self.request.event {
			HookEvent::CommitMsg => self.message_run(context),
			HookEvent::PreCommit | HookEvent::PreMergeCommit => self.index_run(context),
			HookEvent::PrePush => PushRun { hook: self }.run(context),
		}
	}

	pub(crate) fn run_request(&self, open: OpenRequest, stage: Stage) -> RunRequest {
		RunRequest {
			fix: false,
			open,
			option: PlanOption {
				choice: CheckChoice::Every,
				force: false,
				full: false,
				name_list: Vec::new(),
				offline: false,
				path_list: Vec::new(),
				skip_list: self.skip_list(),
				stage,
			},
			run: RunOption {
				fail_fast: false,
				job_count: None,
				output: Output::Report,
				timeout: None,
				verbose: false,
			},
			typed: TypedScope {
				file_list: Vec::new(),
				has_stage: stage == Stage::Commit,
			},
		}
	}

	fn skip_list(&self) -> Vec<String> {
		self.host
			.caller
			.variable(SKIP_VARIABLE)
			.map_or_default(|value| value.to_string_lossy().into_owned())
			.split([',', ' '])
			.filter(|name| !name.is_empty())
			.map(ToOwned::to_owned)
			.collect()
	}

	pub(crate) fn start<'call>(
		&'call self,
		request: &'call RunRequest,
		repair: RepairRule,
	) -> Start<'call> {
		Start {
			argument_list: self.argument_list,
			clock: self.clock,
			guards_index: false,
			host: self.host,
			needs_setting: false,
			option: self.option,
			protects_branch: false,
			ref_name: RefName::default(),
			repair,
			request,
			stdin: &self.request.stdin,
		}
	}
}

#[must_use]
pub fn run_hook(
	host: &EngineHost<'_>,
	request: &HookRequest,
	argument_list: &[OsString],
	option: OutputOption,
	mut context: Context<'_>,
) -> Exit {
	let clock: Arc<dyn Clock> = Arc::new((context.clock)());
	HookRun {
		argument_list,
		clock: &clock,
		host,
		option,
		request,
	}
	.run(&mut context)
}
