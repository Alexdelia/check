use app::{Context, Exit};
use hook::{PushUpdate, push_update_list};
use setting::Stage;
use tree::Git;
use workspace::{BaseRule, OpenRequest, Target};

use crate::RunRequest;
use crate::fix_pass::RepairRule;
use crate::hook_run::HookRun;
use crate::ref_name::RefName;
use crate::report_session::ReportSession;
use crate::run::{Start, StartEnd};
use crate::run_error::RunError;
use crate::worse_exit::worse_exit;

const BRANCH_PREFIX: &str = "refs/heads/";
const TAG_PREFIX: &str = "refs/tags/";

pub(crate) struct PushRun<'run> {
	pub hook: &'run HookRun<'run>,
}

struct PushedRef {
	name: String,
	request: RunRequest,
}

impl PushRun<'_> {
	fn commit(&self, update: &PushUpdate) -> Option<String> {
		if update.remote_ref.starts_with(BRANCH_PREFIX) {
			return Some(update.local_id.clone());
		}
		let host = self.hook.host;
		let git = Git::discover(host.capture, &host.caller.directory)
			.ok()
			.flatten();
		git.map_or_else(
			|| Some(update.local_id.clone()),
			|found| {
				found
					.commit(&update.local_id)
					.ok()
					.flatten()
					.map(|commit| commit.to_string())
			},
		)
	}

	fn judged(&self, context: &mut Context<'_>, pushed_list: &[PushedRef]) -> Exit {
		let start_list: Vec<Start<'_>> = pushed_list
			.iter()
			.map(|pushed| Start {
				ref_name: RefName((pushed_list.len() > 1).then_some(pushed.name.as_str())),
				..self.hook.start(&pushed.request, RepairRule::Never)
			})
			.collect();
		let mut part_list = Vec::new();
		let mut worst = Exit::Ok;
		for start in &start_list {
			match start.opened(context) {
				Ok(part) => part_list.push(part),
				Err(StartEnd::Pinned(exit)) => return exit,
				Err(StartEnd::Ran(exit)) => worst = worse_exit(worst, exit),
			}
			if worst.code() > Exit::signaled(0).code() {
				return worst;
			}
		}
		match start_list.first() {
			Some(start) if !part_list.is_empty() => {
				worse_exit(worst, ReportSession { part_list, start }.run(context))
			}
			Some(_) | None => worst,
		}
	}

	fn pushed_list(&self, update_list: &[PushUpdate]) -> Vec<PushedRef> {
		let mut pushed_list: Vec<PushedRef> = Vec::new();
		for update in update_list.iter().filter(|update| !update.is_deletion()) {
			let Some(commit) = self.commit(update) else {
				continue;
			};
			let target = Target::Commit(commit);
			if pushed_list
				.iter()
				.any(|known| known.request.open.target == target)
			{
				continue;
			}
			let open = OpenRequest {
				base: BaseRule::Remote,
				target,
			};
			pushed_list.push(PushedRef {
				name: short_name(&update.remote_ref).to_owned(),
				request: self.hook.run_request(open, Stage::Push),
			});
		}
		pushed_list
	}

	pub(crate) fn run(&self, context: &mut Context<'_>) -> Exit {
		match push_update_list(&self.hook.request.stdin) {
			Ok(update_list) => self.judged(context, &self.pushed_list(&update_list)),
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

fn short_name(ref_name: &str) -> &str {
	ref_name
		.strip_prefix(BRANCH_PREFIX)
		.or_else(|| ref_name.strip_prefix(TAG_PREFIX))
		.unwrap_or(ref_name)
}
