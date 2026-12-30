use std::collections::BTreeMap;
use std::rc::Rc;

use app::Exit;
use plan::{Scope, SkipReason};
use ui::{Notice, Prose, prose};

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
			let names = not_run_list.join(", ");
			tell_kept(run, &format!("not run: {names}"), None);
		}
		let manual_list = self.hint.manual_list().join(" ");
		if !manual_list.is_empty() {
			tell_kept(run, &format!("not run: {manual_list} (manual)"), None);
		}
		if self.judged_count() == 0 {
			self.tell_unjudged(run, !not_run_list.is_empty());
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

	fn tell_unjudged(&self, run: &CheckRun<'_>, is_left_out: bool) {
		let scope = &self.hint.opened.scope;
		if scope.whole.is_some() || is_left_out {
			tell_kept(run, "nothing was judged", None);
		} else {
			let help = prose!("{}", hinted(&self.hint.full()));
			tell_kept(run, &untouched_text(scope), Some(help));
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

fn tell_kept(run: &CheckRun<'_>, text: &str, help: Option<Prose>) {
	let told = run.ref_name.named(text);
	run.warn_run(&Notice {
		help,
		prose: prose!("{}", message(&told)),
	});
	run.warning_list.borrow_mut().push(told);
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
