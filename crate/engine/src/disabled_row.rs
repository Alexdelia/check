use std::time::Duration;

use ui::ReportOutcome;

use crate::check_run::CheckRun;
use crate::message::message;

pub(crate) const DISABLED: &str = "disabled";

pub(crate) fn tell_disabled(run: &CheckRun<'_>) {
	for name in &run.opened.disabled_list {
		if let Ok(row) = run.session.report_row(run.ref_name.label(name)) {
			row.info(vec![message(DISABLED)]);
			row.finished(ReportOutcome::Skipped, Duration::ZERO);
		}
	}
}
