use std::io;
use std::path::Path;

use environment::EnvironmentSource;
use workspace::{ShellState, Workspace};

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
		is_tracked: &|path| is_tracked(workspace, path),
		now: request.now,
		root: &workspace.root,
		shell: match &workspace.shell {
			ShellState::Absent(_) | ShellState::Failed(_) | ShellState::None => None,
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

fn is_tracked(workspace: &Workspace, path: &Path) -> bool {
	let listing = &workspace.listing;
	workspace.git.is_some() && listing.tree.contains(path) && !listing.untracked_set.contains(path)
}
