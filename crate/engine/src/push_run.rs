use std::ffi::OsString;

use app::{Context, Exit};
use environment::{Caller, takes_push_variable};
use hook::{PushUpdate, push_update_list};
use setting::Stage;
use tree::{Git, GitError};
use workspace::{BaseRule, Target};

use crate::fix_pass::RepairRule;
use crate::hook_run::HookRun;
use crate::push_variable::Push;
use crate::ref_name::RefName;
use crate::report_session::ReportSession;
use crate::run::{Start, StartEnd};
use crate::run_error::RunError;
use crate::session_part::SessionPart;
use crate::worse_exit::worse_exit;
use crate::{EngineHost, RunRequest};

const BRANCH_PREFIX: &str = "refs/heads/";
const TAG_PREFIX: &str = "refs/tags/";

pub(crate) struct PushRun<'run> {
	pub hook: &'run HookRun<'run>,
}

struct PushedRef {
	caller: Caller,
	name: String,
	request: RunRequest,
}

impl PushedRef {
	fn is_same_work(&self, other: &Self) -> bool {
		self.request.open.target == other.request.open.target
	}
}

impl PushRun<'_> {
	fn judged(&self, context: &mut Context<'_>, pushed_list: &[PushedRef]) -> Exit {
		let host_list: Vec<EngineHost<'_>> = pushed_list
			.iter()
			.map(|pushed| EngineHost {
				caller: &pushed.caller,
				..*self.hook.host
			})
			.collect();
		let is_single = pushed_list
			.windows(2)
			.all(|pair| matches!(pair, [left, right] if left.is_same_work(right)));
		let start_list: Vec<Start<'_>> = pushed_list
			.iter()
			.zip(&host_list)
			.map(|(pushed, host)| Start {
				host,
				ref_name: RefName((!is_single).then_some(pushed.name.as_str())),
				..self.hook.start(&pushed.request, RepairRule::Never)
			})
			.collect();
		let mut part_list: Vec<SessionPart<'_>> = Vec::new();
		let mut refused_list: Vec<&Target> = Vec::new();
		let mut worst = Exit::Ok;
		for start in &start_list {
			let is_refused = refused_list.contains(&&start.request.open.target);
			if is_refused || is_judged_already(&part_list, start) {
				continue;
			}
			match start.opened(context) {
				Ok(part) => part_list.push(part),
				Err(StartEnd::Pinned(exit)) => return exit,
				Err(StartEnd::Ran(exit)) => {
					refused_list.push(&start.request.open.target);
					worst = worse_exit(worst, exit);
				}
			}
			if worst.code() > Exit::signaled(0).code() {
				return worst;
			}
		}
		if is_single && part_list.len() > 1 {
			for (part, pushed) in part_list.iter_mut().zip(pushed_list) {
				part.ref_name = RefName(Some(&pushed.name));
			}
		}
		match start_list.first() {
			Some(start) if !part_list.is_empty() => {
				worse_exit(worst, ReportSession { part_list, start }.run(context))
			}
			Some(_) | None => worst,
		}
	}

	fn pushed_list(&self, update_list: &[PushUpdate]) -> Result<Vec<PushedRef>, GitError> {
		let host = self.hook.host;
		let git = Git::discover(host.capture, &host.caller.directory)
			.ok()
			.flatten();
		let argument = |position: usize| {
			let given = self.hook.request.argument_list.get(position);
			given.map_or_default(OsString::as_os_str)
		};
		let push = Push {
			caller: host.caller,
			git: git.as_ref(),
			remote: argument(0),
			url: argument(1),
		};
		let mut pushed_list: Vec<PushedRef> = Vec::new();
		for update in update_list.iter().filter(|update| !update.is_deletion()) {
			let Some(commit) = pushed_commit(git.as_ref(), update) else {
				continue;
			};
			let target = Target::Commit(commit);
			let open = self.hook.open_request(BaseRule::Remote, target);
			pushed_list.push(PushedRef {
				caller: push.caller_of(update)?,
				name: short_name(&update.remote_ref).to_owned(),
				request: self.hook.run_request(open, Stage::Push),
			});
		}
		Ok(pushed_list)
	}

	pub(crate) fn run(&self, context: &mut Context<'_>) -> Exit {
		match push_update_list(&self.hook.request.stdin) {
			Ok(update_list) => match self.pushed_list(&update_list) {
				Ok(pushed_list) => self.judged(context, &pushed_list),
				Err(error) => self
					.hook
					.refused(context, &RunError::new(Exit::OsError, error.to_string())),
			},
			Err(error) => {
				let refusal = RunError {
					help: error.help.clone(),
					..RunError::new(Exit::Usage, error.message)
				};
				self.hook.refused(context, &refusal)
			}
		}
	}
}

fn is_judged_already(part_list: &[SessionPart<'_>], start: &Start<'_>) -> bool {
	part_list.iter().any(|part| {
		part.request.open.target == start.request.open.target
			&& !part
				.opened
				.workspace
				.project
				.check_list
				.iter()
				.any(takes_push_variable)
	})
}

fn pushed_commit(git: Option<&Git<'_>>, update: &PushUpdate) -> Option<String> {
	let Some(peeling) = git.filter(|_| !update.remote_ref.starts_with(BRANCH_PREFIX)) else {
		return Some(update.local_id.clone());
	};
	peeling
		.commit(&update.local_id)
		.ok()
		.flatten()
		.map(|commit| commit.to_string())
}

fn short_name(ref_name: &str) -> &str {
	ref_name
		.strip_prefix(BRANCH_PREFIX)
		.or_else(|| ref_name.strip_prefix(TAG_PREFIX))
		.unwrap_or(ref_name)
}
