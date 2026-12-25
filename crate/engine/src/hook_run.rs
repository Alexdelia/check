use std::collections::BTreeSet;
use std::ffi::OsString;
use std::path::PathBuf;
use std::sync::Arc;

use app::{Context, Exit};
use capture::{Call, Captured};
use clock::Clock;
use hook::{GUARD_VARIABLE, HookDirectory, HookEvent, push_update_list};
use plan::PlanOption;
use setting::Stage;
use ui::OutputOption;
use workspace::{BaseRule, OpenRequest, Target};

use crate::fix_pass::RepairRule;
use crate::forwarded::forwarded;
use crate::pinned::PINNED_VARIABLE;
use crate::run::{Start, StartEnd};
use crate::run_error::RunError;
use crate::{EngineHost, Output, RunOption, RunRequest};

const INDEX_VARIABLE: &str = "GIT_INDEX_FILE";
const PARTIAL_INDEX_PREFIX: &str = "next-index-";
const SKIP_VARIABLE: &str = "CHECK_SKIP";

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct HookRequest {
	pub argument_list: Vec<OsString>,
	pub event: HookEvent,
	pub stdin: Vec<u8>,
}

struct HookRun<'run> {
	argument_list: &'run [OsString],
	clock: &'run Arc<dyn Clock>,
	host: &'run EngineHost<'run>,
	option: OutputOption,
	request: &'run HookRequest,
}

impl HookRun<'_> {
	fn index_file(&self) -> Option<PathBuf> {
		self.host
			.caller
			.variable(INDEX_VARIABLE)
			.filter(|value| !value.is_empty())
			.map(|value| self.host.caller.directory.join(value))
	}

	fn index_run(&self, context: &mut Context<'_>) -> Exit {
		let index_file = self.index_file();
		let is_partial = index_file
			.as_ref()
			.and_then(|path| path.file_name())
			.is_some_and(|name| name.to_string_lossy().starts_with(PARTIAL_INDEX_PREFIX));
		let repair = if is_partial {
			RepairRule::Never
		} else {
			RepairRule::Index(index_file.clone())
		};
		let open = OpenRequest {
			base: BaseRule::Head,
			target: Target::Index(index_file),
		};
		self.started(context, open, Stage::Commit, repair).exit()
	}

	fn is_set(&self, variable: &str) -> bool {
		self.host
			.caller
			.variable(variable)
			.is_some_and(|value| !value.is_empty())
	}

	fn legacy(&self) -> Result<Option<Captured>, RunError> {
		if self.is_set(PINNED_VARIABLE) {
			return Ok(None);
		}
		let unavailable = |message: String| RunError::new(Exit::Unavailable, message);
		let directory = &self.host.caller.directory;
		let found = HookDirectory::find_running(self.host.capture, directory).map_err(|error| {
			RunError {
				help: error.help.clone(),
				..unavailable(error.message)
			}
		})?;
		let Some(program) = found.legacy(self.request.event) else {
			return Ok(None);
		};
		let call = Call::new(&program, directory)
			.argument_list(&self.request.argument_list)
			.with_stdin(self.request.stdin.as_slice());
		self.host.capture.run(&call).map(Some).map_err(|error| {
			unavailable(format!(
				"cannot run {program}: {error}",
				program = program.display()
			))
		})
	}

	fn message_run(&self, context: &mut Context<'_>) -> Exit {
		let Some(path) = self.request.argument_list.first() else {
			let error = RunError::usage(
				"commit-msg needs the message file",
				"check hook run commit-msg .git/COMMIT_EDITMSG",
			);
			return self.refused(context, &error);
		};
		let open = OpenRequest {
			base: BaseRule::Head,
			target: Target::Message(self.host.caller.directory.join(path)),
		};
		self.started(context, open, Stage::Message, RepairRule::Never)
			.exit()
	}

	fn push_run(&self, context: &mut Context<'_>) -> Exit {
		let update_list = match push_update_list(&self.request.stdin) {
			Ok(update_list) => update_list,
			Err(error) => {
				let refusal = RunError {
					help: error.help.clone(),
					..RunError::new(Exit::Usage, error.message)
				};
				return self.refused(context, &refusal);
			}
		};
		let mut seen_set = BTreeSet::new();
		let mut worst = Exit::Ok;
		for update in update_list.iter().filter(|update| !update.is_deletion()) {
			if !seen_set.insert(&update.local_id) {
				continue;
			}
			let open = OpenRequest {
				base: BaseRule::Remote,
				target: Target::Commit(update.local_id.clone()),
			};
			match self.started(context, open, Stage::Push, RepairRule::Never) {
				StartEnd::Pinned(exit) => return exit,
				StartEnd::Ran(exit) => worst = worse(worst, exit),
			}
			if worst.code() > Exit::signaled(0).code() {
				return worst;
			}
		}
		worst
	}

	fn refused(&self, context: &mut Context<'_>, error: &RunError) -> Exit {
		let request = self.run_request(
			OpenRequest {
				base: BaseRule::Head,
				target: Target::Worktree,
			},
			Stage::Commit,
		);
		self.start(&request, RepairRule::Never)
			.refused(context, error)
	}

	fn run(&self, context: &mut Context<'_>) -> Exit {
		if self.is_set(GUARD_VARIABLE) {
			let text = "check: not run again inside a check\n";
			let _: Option<()> = context.stdio.machine().err(text).ok();
			return Exit::Ok;
		}
		match self.legacy() {
			Err(error) => return self.refused(context, &error),
			Ok(Some(captured)) => {
				let exit = forwarded(context.stdio, &captured);
				if exit != Exit::Ok {
					return exit;
				}
			}
			Ok(None) => {}
		}
		match self.request.event {
			HookEvent::CommitMsg => self.message_run(context),
			HookEvent::PreCommit | HookEvent::PreMergeCommit => self.index_run(context),
			HookEvent::PrePush => self.push_run(context),
		}
	}

	fn run_request(&self, open: OpenRequest, stage: Stage) -> RunRequest {
		RunRequest {
			fix: false,
			open,
			option: PlanOption {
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

	fn start<'call>(&'call self, request: &'call RunRequest, repair: RepairRule) -> Start<'call> {
		Start {
			argument_list: self.argument_list,
			clock: self.clock,
			host: self.host,
			needs_setting: false,
			option: self.option,
			repair,
			request,
			stdin: &self.request.stdin,
		}
	}

	fn started(
		&self,
		context: &mut Context<'_>,
		open: OpenRequest,
		stage: Stage,
		repair: RepairRule,
	) -> StartEnd {
		let request = self.run_request(open, stage);
		self.start(&request, repair).run(context)
	}
}

pub(crate) fn worse(known: Exit, new: Exit) -> Exit {
	if new == Exit::Ok || (known == Exit::Code(1) && new == Exit::Unavailable) {
		known
	} else {
		new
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
