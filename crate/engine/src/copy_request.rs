use std::sync::Arc;

use plan::{PlanState, PlannedCheck, ReadyCheck, neighbor_list, unheld_list};
use workspace::CopyRequest;

use crate::check_run::CheckRun;

pub(crate) fn copy_request(run: &CheckRun<'_>) -> CopyRequest {
	let opened = run.opened;
	let workspace = &opened.workspace;
	let cache = workspace.repository.snapshot();
	let mut request = CopyRequest {
		forgets_state: opened.is_forced,
		ignored_list: run.unheld.borrow().iter().cloned().collect(),
		..CopyRequest::default()
	};
	for (planned, ready) in opened.check_list.iter().filter_map(ready_check) {
		request
			.environment_list
			.extend(ready.environment.environment_list.iter().cloned());
		request
			.ignored_list
			.extend(ready.ignored_list.iter().cloned());
		let unheld = unheld_list(planned, &opened.store, workspace);
		request.ignored_list.extend(unheld.unwrap_or_default());
		request
			.neighbor_list
			.extend(neighbor_list(planned, &workspace.root, &cache));
	}
	for path_list in [
		&mut request.environment_list,
		&mut request.ignored_list,
		&mut request.neighbor_list,
	] {
		path_list.sort_unstable();
		path_list.dedup();
	}
	request
}

fn ready_check(planned: &Arc<PlannedCheck>) -> Option<(&PlannedCheck, &ReadyCheck)> {
	match &planned.state {
		PlanState::Ready(ready) => Some((planned, ready)),
		PlanState::Blocked(_) | PlanState::Skipped(_) => None,
	}
}
