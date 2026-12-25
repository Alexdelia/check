use std::fs;
use std::path::PathBuf;
use std::time::Duration;

use shell::ShellError;
use ui::{ReportDetailBlock, ReportOutcome};
use workspace::{ShellState, Workspace};

use crate::check_end::Warning;
use crate::check_run::CheckRun;
use crate::message::message;
use crate::row_end::{tell_tail, without_line};
use crate::run_error::RunError;
use crate::source_excerpt::source_excerpt;

const NAME: &str = "shell";

fn log(run: &CheckRun<'_>, error: &ShellError) -> Option<PathBuf> {
	if error.output.is_empty() {
		return None;
	}
	let path = run.session.run_dir().join(run.ref_name.log(NAME));
	match fs::write(&path, format!("{output}\n", output = error.output)) {
		Ok(()) => Some(path),
		Err(cause) => {
			run.warn_once(&Warning::new(format!("cannot write a log: {cause}")));
			None
		}
	}
}

pub(crate) const fn shell_error(workspace: &Workspace) -> Option<&ShellError> {
	match &workspace.shell {
		ShellState::Failed(error) => Some(error),
		ShellState::None | ShellState::Ready(_) => None,
	}
}

pub(crate) fn tell_shell(run: &CheckRun<'_>) -> Option<PathBuf> {
	let error = shell_error(&run.opened.workspace)?;
	let row = run.session.report_row(run.ref_name.label(NAME)).ok()?;
	let known = RunError::from(error);
	let head = message(&known.text());
	let excerpt = source_excerpt(&error.output);
	if excerpt.is_empty() {
		let rest = without_line(&error.output, |line| {
			line.trim_end_matches('.')
				.eq_ignore_ascii_case(&error.message)
		});
		tell_tail(&row, head, &rest, known.help.as_deref());
	} else {
		row.detail(ReportDetailBlock::new(
			head,
			None,
			excerpt
				.into_iter()
				.map(|line| vec![message(line)])
				.collect(),
		));
	}
	let path = log(run, error);
	if let Some(known_path) = &path {
		row.log_pointer(known_path);
	}
	row.finished(ReportOutcome::Failed, Duration::ZERO);
	path
}
