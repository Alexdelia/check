use std::io;
use std::path::Path;

use trace::Trace;
use tree::Git;

use crate::check_job::CheckJob;
use crate::execution::Execution;
use crate::tracing::RunTrace;

pub(crate) fn asked_another_repository(
	job: &CheckJob<'_>,
	execution: &Execution<'_>,
	trace: &io::Result<RunTrace>,
) -> bool {
	let (Ok(RunTrace::Traced(known)), Some(git)) = (trace, &job.run.opened.workspace.git) else {
		return false;
	};
	!execution.admission.place.has_judged_repository && has_asked(known, git)
}

fn has_asked(trace: &Trace, git: &Git<'static>) -> bool {
	let is_inside = |path: &Path, folder: &Path| path != folder && path.starts_with(folder);
	trace
		.access_map
		.keys()
		.any(|path| is_inside(path, git.git_dir()) || is_inside(path, git.common_dir()))
}
