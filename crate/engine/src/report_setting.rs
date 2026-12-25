use std::time::Duration;

use app::Context;
use ui::{ReportConfig, ReportHeartbeat, ReportShown, ReportStream, ReportTally};

const DETAIL_LINE_LIMIT: usize = 21;
const DIAGNOSTIC_LIMIT: usize = 30;
const FAILED_LABEL_LIMIT: usize = 10;
const HEARTBEAT: ReportHeartbeat = ReportHeartbeat {
	after: Duration::from_secs(20),
	every: Duration::from_mins(1),
};
const RUN_DIAGNOSTIC_LIMIT: usize = 60;

#[must_use]
pub fn report_setting(context: &Context<'_>, verbose: bool) -> ReportConfig {
	let is_watched = context.stdio.terminal().is_terminal && !context.env.ui.claude_code;
	ReportConfig {
		detail_line_limit: DETAIL_LINE_LIMIT,
		diagnostic_limit: DIAGNOSTIC_LIMIT,
		failed_label_limit: FAILED_LABEL_LIMIT,
		heartbeat: Some(HEARTBEAT),
		run_diagnostic_limit: Some(RUN_DIAGNOSTIC_LIMIT),
		shown: if verbose {
			ReportShown::Every
		} else if is_watched {
			ReportShown::Executed
		} else {
			ReportShown::Failed
		},
		stream: ReportStream::Stdout,
		tally: ReportTally::Every,
		verbose,
		..ReportConfig::default()
	}
}
