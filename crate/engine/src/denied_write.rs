use std::iter::once;
use std::path::{Path, PathBuf};

use trace::WriteGuard;

use crate::check_end::CheckEnd;
use crate::check_job::CheckJob;
use crate::execution::Execution;
use crate::shared_package::{breakage, broken_end};
use crate::tracing::Tracer;
use crate::workplace::Workplace;

const ROOT_HELP: &str = "write {root} where the command names the worktree";
const INSTALL_HELP: &str = "take the install out of the command";

pub(crate) fn denied_end(job: &CheckJob<'_>, execution: &Execution<'_>) -> Option<CheckEnd> {
	let tracer = execution.prepared.tracing.tracer();
	let path = tracer.and_then(Tracer::denied_path)?;
	let root = &job.run.opened.workspace.root;
	let (message, help) = denied_text(root, &job.ready.environment.environment_list, &path);
	Some(broken_end(breakage(message, help.to_owned())))
}

pub(crate) fn denied_text(
	root: &Path,
	environment_list: &[PathBuf],
	path: &Path,
) -> (String, &'static str) {
	let inside = environment_list.iter().find_map(|environment| {
		let real = environment.canonicalize().ok()?;
		let name = path.strip_prefix(&real).ok()?.to_path_buf();
		Some((environment, name))
	});
	let Some((environment, name)) = inside else {
		let name = path.strip_prefix(root).unwrap_or(path);
		let message = format!(
			"tried to change {name} of the worktree",
			name = name.display()
		);
		return (message, ROOT_HELP);
	};
	let place = environment.strip_prefix(root).map_or_else(
		|_| environment.display().to_string(),
		|own| format!("{own} of the worktree", own = own.display()),
	);
	let message = if name.as_os_str().is_empty() {
		format!("tried to change {place}")
	} else {
		format!("tried to change {place}: {name}", name = name.display())
	};
	(message, INSTALL_HELP)
}

pub(crate) fn write_guard(job: &CheckJob<'_>, place: &Workplace) -> WriteGuard {
	if !place.is_snapshot() {
		return WriteGuard::default();
	}
	let workspace = &job.run.opened.workspace;
	let environment_list = &job.ready.environment.environment_list;
	let guarded_list: Vec<PathBuf> = once(workspace.root.clone())
		.chain(environment_list.iter().cloned())
		.collect();
	let free_list: Vec<PathBuf> = [
		place.root.clone(),
		place.target.clone(),
		job.run.lease_parent(),
		workspace.cache.root().to_path_buf(),
	]
	.into_iter()
	.chain(job.run.private_path())
	.collect();
	WriteGuard::new(&guarded_list, &free_list)
}
