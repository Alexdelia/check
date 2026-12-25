use std::collections::BTreeMap;
use std::rc::Rc;

use app::Exit;
use plan::{Scope, SkipReason};
use ui::{Notice, prose};

use crate::check_end::{CheckEnd, Verdict};
use crate::check_run::CheckRun;
use crate::finding_view::counted;
use crate::message::message;
use crate::repair_hint::RepairHint;
use crate::row_end::skip_text;
use crate::run_hint::{RunHint, hinted};
use crate::shell_row::shell_error;

const FAILED: Exit = Exit::Code(1);

pub(crate) struct RunOutcome<'run> {
	pub end_map: &'run BTreeMap<String, Rc<CheckEnd>>,
	pub hidden: usize,
	pub hint: RunHint<'run>,
}

impl RunOutcome<'_> {
	pub(crate) fn exit(&self) -> Exit {
		let failed_list: Vec<_> = self
			.end_map
			.values()
			.filter(|end| end.is_failure() || matches!(end.verdict, Verdict::NotRun(_)))
			.collect();
		let is_shell_ready = shell_error(&self.hint.opened.workspace).is_none();
		if failed_list.is_empty() && is_shell_ready {
			return Exit::Ok;
		}
		let is_only = |is_cause: fn(&CheckEnd) -> bool| {
			failed_list.iter().all(|end| {
				is_cause(end)
					|| matches!(&end.verdict, Verdict::NotRun(reason) if reason.starts_with("after "))
			}) && failed_list.iter().any(|end| is_cause(end))
		};
		if !is_shell_ready {
			FAILED
		} else if is_only(CheckEnd::is_missing_program) {
			Exit::Unavailable
		} else if is_only(|end| end.is_refused) {
			Exit::OsError
		} else {
			FAILED
		}
	}

	fn judged_count(&self) -> usize {
		self.end_map
			.values()
			.filter(|end| !matches!(end.verdict, Verdict::Skipped(_)))
			.count()
	}

	fn not_run_list(&self) -> Vec<String> {
		self.end_map
			.iter()
			.filter_map(|(name, end)| match &end.verdict {
				Verdict::NotRun(reason) => Some(format!("{name} ({reason})")),
				Verdict::Skipped(reason @ (SkipReason::Offline | SkipReason::Skipped)) => {
					Some(format!("{name} ({reason})", reason = skip_text(*reason)))
				}
				Verdict::Broken(_) | Verdict::Failed | Verdict::Passed | Verdict::Skipped(_) => {
					None
				}
			})
			.collect()
	}

	pub(crate) fn tell(&self, run: &CheckRun<'_>) {
		let not_run_list = self.not_run_list();
		if !not_run_list.is_empty() {
			let text = format!("not run: {names}", names = not_run_list.join(", "));
			run.warn_run(&Notice::from(prose!(
				"{}",
				message(&run.ref_name.named(&text))
			)));
		}
		let manual_list = self.hint.manual_list().join(" ");
		if !manual_list.is_empty() {
			run.warn_run(&Notice::from(prose!(
				"not run: {} (manual)",
				message(&manual_list)
			)));
		}
		if self.judged_count() == 0 {
			run.warn_run(&self.unjudged_notice(run, !not_run_list.is_empty()));
		}
		if self.hidden > 0 {
			run.session.warn_with_help(
				None,
				prose!("findings not shown: {}", counted(self.hidden)),
				prose!("{}", hinted(&report_command(run))),
			);
		}
		RepairHint {
			end_map: self.end_map,
			hint: self.hint,
			run,
		}
		.tell();
	}

	fn unjudged_notice(&self, run: &CheckRun<'_>, is_left_out: bool) -> Notice {
		let scope = &self.hint.opened.scope;
		if scope.whole.is_some() || is_left_out {
			let text = run.ref_name.named("nothing was judged");
			return Notice::from(prose!("{}", message(&text)));
		}
		Notice {
			help: Some(prose!("{}", hinted(&self.hint.full()))),
			prose: prose!("{}", message(&run.ref_name.named(&untouched_text(scope)))),
		}
	}
}

fn report_command(run: &CheckRun<'_>) -> Vec<String> {
	let name = run
		.session
		.run_dir()
		.file_name()
		.unwrap_or_default()
		.to_string_lossy()
		.into_owned();
	["check", "report", "--all", &name]
		.map(str::to_owned)
		.to_vec()
}

fn untouched_text(scope: &Scope) -> String {
	let since = scope
		.base
		.as_ref()
		.map_or_else(String::new, |base| format!(" since {base}"));
	if scope.is_empty() {
		format!("no file touched{since}: nothing was judged")
	} else {
		format!(
			"no check is for the files touched{since} ({count}): nothing was judged",
			count = scope.touched_set.len()
		)
	}
}
