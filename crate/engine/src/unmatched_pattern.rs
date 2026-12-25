use finding::{Parser, ToolOutput};
use plan::PlannedCheck;
use setting::Kind;

use crate::check_end::{CheckEnd, Verdict};

pub(crate) fn is_pattern_unmatched(planned: &PlannedCheck, end: &CheckEnd) -> bool {
	let Kind::Command(command) = &planned.check.kind else {
		return false;
	};
	planned.check.preset.is_none()
		&& end.verdict == Verdict::Failed
		&& matches!(command.parser, Parser::Pattern(_))
		&& command
			.parser
			.parse(ToolOutput {
				stderr: &[],
				stdout: end.text.as_bytes(),
			})
			.finding_list
			.is_empty()
}
