use std::collections::BTreeMap;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use capture::{LocalFuture, on_thread};
use plan::{PlannedCheck, ReadyCheck};
use rewrite::UnsettledCause;
use tree::ByteRule;
use verdict::Subject;
use workspace::Workspace;

use crate::content_fix::repair_subject_list;

pub(crate) fn refusal_list(
	workspace: &Workspace,
	held_map: &BTreeMap<PathBuf, ByteRule>,
	path_list: &[PathBuf],
) -> io::Result<Vec<Option<UnsettledCause>>> {
	let asked_list: Vec<&Path> = path_list.iter().map(PathBuf::as_path).collect();
	workspace
		.view()
		.read_list(&asked_list)
		.into_iter()
		.zip(asked_list)
		.map(|(content, path)| {
			let rule = held_map.get(path).copied();
			Ok(content?.and_then(|known| UnsettledCause::against_change(rule, &known)))
		})
		.collect()
}

pub(crate) fn writable_subject_list<'run>(
	workspace: &Arc<Workspace>,
	planned: &'run PlannedCheck,
	ready: &'run ReadyCheck,
) -> LocalFuture<'run, io::Result<Vec<Subject>>> {
	let known = Arc::clone(workspace);
	Box::pin(async move {
		let (file_list, whole_list): (Vec<Subject>, Vec<Subject>) =
			repair_subject_list(planned, ready)
				.into_iter()
				.partition(|subject| subject.path().is_some());
		let path_list: Vec<PathBuf> = file_list
			.iter()
			.filter_map(|subject| subject.path().map(Path::to_path_buf))
			.collect();
		let held_map = ready.held_map.clone();
		let refusal_list = on_thread(move || refusal_list(&known, &held_map, &path_list)).await??;
		let writable = file_list
			.into_iter()
			.zip(refusal_list)
			.filter(|(_, refusal)| refusal.is_none())
			.map(|(subject, _)| subject);
		Ok(whole_list.into_iter().chain(writable).collect())
	})
}
