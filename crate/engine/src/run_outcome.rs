use std::collections::BTreeMap;
use std::rc::Rc;
use std::time::Duration;

use app::Exit;
use plan::{Scope, SkipReason};
use proc::{ReportRowHandle, Session};
use setting::Kind;
use shell::ShellError;
use ui::{Label, Notice, Prose, ReportOutcome, prose};
use workspace::{ShellState, Workspace};

use crate::check_end::{CheckEnd, Verdict};
use crate::check_run::CheckRun;
use crate::finding_view::counted;
use crate::message::message;
use crate::opened::Opened;
use crate::row_end::{skip_text, tell_tail};
use crate::run_error::RunError;

const FAILED: Exit = Exit::Code(1);

pub(crate) struct RunOutcome<'run> {
	pub end_map: &'run BTreeMap<String, Rc<CheckEnd>>,
	pub hidden: usize,
	pub is_repaired: bool,
	pub opened: &'run Opened,
}

impl RunOutcome<'_> {
	pub(crate) fn exit(&self) -> Exit {
		let failed_list: Vec<_> = self
			.end_map
			.values()
			.filter(|end| end.is_failure() || matches!(end.verdict, Verdict::NotRun(_)))
			.collect();
		if failed_list.is_empty() && shell_error(&self.opened.workspace).is_none() {
			return Exit::Ok;
		}
		let is_only_missing = !failed_list.is_empty()
			&& failed_list.iter().all(|end| {
				end.is_missing_program()
					|| matches!(&end.verdict, Verdict::NotRun(reason) if reason.starts_with("after "))
			})
			&& failed_list.iter().any(|end| end.is_missing_program());
		if is_only_missing && shell_error(&self.opened.workspace).is_none() {
			Exit::Unavailable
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

	fn repairable_list(&self) -> Vec<&str> {
		self.opened
			.check_list
			.iter()
			.filter(|planned| {
				self.end_map
					.get(&planned.check.name)
					.is_some_and(|end| matches!(end.verdict, Verdict::Failed))
			})
			.filter(|planned| match &planned.check.kind {
				Kind::Command(command) => command.fix.is_some(),
				Kind::Format(_) => true,
				Kind::Policy(policy) => policy.repairs(),
				Kind::Test(_) => false,
			})
			.map(|planned| planned.check.name.as_str())
			.collect()
	}

	pub(crate) fn tell(&self, run: &CheckRun<'_>) {
		let not_run_list = self.not_run_list();
		if !not_run_list.is_empty() {
			run.warn_run(&Notice::from(prose!(
				"not run: {}",
				message(&not_run_list.join(", "))
			)));
		}
		if self.judged_count() == 0 {
			run.warn_run(&unjudged_notice(
				&self.opened.scope,
				!not_run_list.is_empty(),
			));
		}
		if self.hidden > 0 {
			run.session.warn_with_help(
				None,
				prose!("findings not shown: {}", counted(self.hidden)),
				prose!("{}", message(&report_command(run.session))),
			);
		}
		self.tell_repairable(run);
	}

	fn tell_repairable(&self, run: &CheckRun<'_>) {
		let name_list = self.repairable_list().join(" ");
		if name_list.is_empty() {
			return;
		}
		if self.is_repaired {
			run.warn_run(&Notice::from(prose!(
				"--fix did not repair all of {}",
				message(&name_list)
			)));
		} else {
			run.warn_run(&Notice::from(prose!(
				"check --fix repairs {}",
				message(&name_list)
			)));
		}
	}
}

fn report_command(session: &Session<'_>) -> String {
	let name = session
		.run_dir()
		.file_name()
		.unwrap_or_default()
		.to_string_lossy()
		.into_owned();
	let run = name.split('+').next().unwrap_or_default();
	format!("check report --all {run}")
}

pub(crate) const fn shell_error(workspace: &Workspace) -> Option<&ShellError> {
	match &workspace.shell {
		ShellState::Failed(error) => Some(error),
		ShellState::None | ShellState::Ready(_) => None,
	}
}

pub(crate) fn tell_shell(session: &Session<'_>, workspace: &Workspace) {
	let Some(error) = shell_error(workspace) else {
		return;
	};
	let label: Label = ui::label!("shell");
	let Ok(row) = session.report_row(label) else {
		return;
	};
	tell_shell_row(&row, error);
	row.finished(ReportOutcome::Failed, Duration::ZERO);
}

fn tell_shell_row(row: &ReportRowHandle<'_>, error: &ShellError) {
	tell_tail(
		row,
		message(&RunError::from(error).text()),
		&error.output,
		None,
	);
}

fn unjudged_notice(scope: &Scope, is_left_out: bool) -> Notice {
	if scope.whole.is_some() || is_left_out {
		return Notice::from(prose!("nothing was judged"));
	}
	let since = scope
		.base
		.as_ref()
		.map_or_else(String::new, |base| format!(" since {base}"));
	let prose: Prose = if scope.is_empty() {
		prose!(
			"{}",
			message(&format!("no file touched{since}: nothing was judged"))
		)
	} else {
		prose!(
			"{}",
			message(&format!(
				"no check is for the files touched{since} ({count}): nothing was judged",
				count = scope.touched_set.len()
			))
		)
	};
	Notice {
		help: Some(prose!("check --full")),
		prose,
	}
}
