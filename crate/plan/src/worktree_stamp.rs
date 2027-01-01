use std::time::SystemTime;

use jiff::Timestamp;
use trace::StampTable;
use workspace::Workspace;

const STAMP_FILE: &str = "stamp";

pub(crate) fn worktree_stamp(workspace: &Workspace, now: Timestamp) -> StampTable {
	let is_recorded = workspace
		.project
		.check_list
		.iter()
		.any(|check| check.recorded);
	SystemTime::try_from(now)
		.ok()
		.filter(|_| is_recorded)
		.map_or_default(|moment| {
			let folder = workspace.repository.worktree(&workspace.root);
			StampTable::open(folder.join(STAMP_FILE), moment)
		})
}
