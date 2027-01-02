use app::Exit;
use workspace::Workspace;

use crate::run_error::RunError;

const PROGRESS_LIST: [(&str, &str); 3] = [
	("CHERRY_PICK_HEAD", "cherry-pick"),
	("MERGE_HEAD", "merge"),
	("REVERT_HEAD", "revert"),
];
const SWITCH: &str = "git switch --create <name>";

pub(crate) fn protected_error(workspace: &Workspace) -> Option<RunError> {
	let protect_list = &workspace.project.hook.protect_list;
	if protect_list.is_empty() {
		return None;
	}
	let git = workspace.git.as_ref()?;
	let branch = match git.branch() {
		Ok(found) => found.filter(|name| protect_list.contains(name))?,
		Err(error) => return Some(RunError::new(Exit::OsError, error.to_string())),
	};
	let going_on = PROGRESS_LIST
		.iter()
		.find(|(file, _)| git.git_dir().join(file).exists());
	Some(RunError {
		help: Some(going_on.map_or_else(
			|| SWITCH.to_owned(),
			|(_, work)| format!("git {work} --abort, then {SWITCH} and {work} there"),
		)),
		..RunError::new(
			Exit::Code(1),
			format!("{branch} is protected by [hook] protect: commit on a branch"),
		)
	})
}
