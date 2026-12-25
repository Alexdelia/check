use std::io;

use environment::EnvironmentSource;
use workspace::ShellState;

use crate::planner::Planner;
use crate::{PlanRequest, PlannedCheck, Scope};

#[derive(Clone, Debug, Default)]
pub struct Plan {
	pub check_list: Vec<PlannedCheck>,
	pub scope: Scope,
	pub warning_list: Vec<String>,
}

pub fn plan(request: &PlanRequest<'_>) -> io::Result<Plan> {
	let workspace = request.workspace;
	let source = EnvironmentSource {
		caller: request.caller,
		capture: request.capture,
		now: request.now,
		root: &workspace.root,
		shell: match &workspace.shell {
			ShellState::Failed(_) | ShellState::None => None,
			ShellState::Ready(env) => Some(env),
		},
		store: request.store.store(),
	};
	Planner::new(
		workspace,
		request.option,
		request.store,
		request.now,
		&|check| source.environment(check),
	)?
	.plan()
}
