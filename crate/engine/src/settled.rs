use plan::{Block, PlanState, PlannedCheck};
use verdict::Breakage;

use crate::check_end::{CheckEnd, Verdict};
use crate::check_job::with_stored_failure;

pub(crate) const AFTER_SHELL: &str = "after shell";

pub(crate) fn settled_end(planned: &PlannedCheck) -> Option<CheckEnd> {
	match &planned.state {
		PlanState::Blocked(block) => Some(blocked_end(block)),
		PlanState::Ready(ready) if ready.run_list.is_empty() => {
			Some(with_stored_failure(ready, CheckEnd::stored(&[])))
		}
		PlanState::Ready(_) => None,
		PlanState::Skipped(reason) => Some(CheckEnd::new(Verdict::Skipped(*reason))),
	}
}

fn blocked_end(block: &Block) -> CheckEnd {
	match block {
		Block::MissingFile(path) => CheckEnd::broken(format!("{path} does not exist")),
		Block::MissingProgram(program_list) => {
			let name_list = program_list.join(", ");
			CheckEnd::new(Verdict::Broken(Breakage {
				help: Some(format!("add {name_list} to the dev shell")),
				message: format!("{name_list} not found"),
				missing_program: Some(name_list),
			}))
		}
		Block::Shell => CheckEnd::not_run(AFTER_SHELL),
	}
}
