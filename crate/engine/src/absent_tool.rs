use plan::{PlanState, SkipReason};
use workspace::ShellState;

use crate::opened::Opened;

pub(crate) fn absent_tool_text(opened: &Opened) -> Option<String> {
	let left_out_list = left_out_list(opened);
	let head = match &opened.workspace.shell {
		ShellState::Absent(absent) => format!(
			"{program} not found: judged with the programs and variables of this machine, not of {needed_by}",
			needed_by = absent.needed_by,
			program = absent.program
		),
		ShellState::Failed(_) | ShellState::None | ShellState::Ready(_)
			if left_out_list.is_empty() =>
		{
			return None;
		}
		ShellState::Failed(_) | ShellState::None | ShellState::Ready(_) => {
			"nix not found".to_owned()
		}
	};
	Some(if left_out_list.is_empty() {
		head
	} else {
		format!("{head}; left out: {names}", names = left_out_list.join(" "))
	})
}

pub(crate) fn left_out_list(opened: &Opened) -> Vec<&str> {
	opened
		.check_list
		.iter()
		.filter(|planned| matches!(planned.state, PlanState::Skipped(SkipReason::WithoutNix)))
		.map(|planned| planned.check.name.as_str())
		.collect()
}
