use std::collections::BTreeSet;

use plan::{Block, PlanState, PlannedCheck};

use crate::check_end::{CheckEnd, Verdict};
use crate::check_run::CheckRun;
use crate::known_failure::with_stored_failure;
use crate::missing_program::missing_breakage;

pub(crate) const AFTER_SHELL: &str = "after shell";

pub(crate) fn settled_end(run: &CheckRun<'_>, planned: &PlannedCheck) -> Option<CheckEnd> {
	match &planned.state {
		PlanState::Blocked(block) => Some(blocked_end(run, block)),
		PlanState::Ready(ready) if ready.run_list.is_empty() => Some(with_stored_failure(
			ready,
			&BTreeSet::new(),
			CheckEnd::stored(&[]),
		)),
		PlanState::Ready(_) => None,
		PlanState::Skipped(reason) => Some(CheckEnd::new(Verdict::Skipped(*reason))),
	}
}

fn blocked_end(run: &CheckRun<'_>, block: &Block) -> CheckEnd {
	match block {
		Block::MissingFile(path) => CheckEnd::broken(format!("{path} does not exist")),
		Block::MissingProgram(program_list) => {
			CheckEnd::new(Verdict::Broken(missing_breakage(run, program_list)))
		}
		Block::Shell => CheckEnd::not_run(AFTER_SHELL),
	}
}
