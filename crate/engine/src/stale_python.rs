use std::collections::BTreeSet;
use std::io;
use std::path::PathBuf;
use std::sync::Arc;

use capture::{LocalFuture, on_thread};
use setting::{Kind, is_closed};
use trace::Trace;

use crate::check_job::CheckJob;
use crate::execution::Execution;
use crate::stale_bytecode::remove_stale_bytecode;
use crate::stale_type_cache::empty_stale_type_cache;
use crate::stale_use::removed_stale_use;
use crate::workplace::Workplace;

const SOURCE_END: &str = "py";

pub(crate) fn remove_stale<'call>(
	job: &'call CheckJob<'call>,
	place: &'call Workplace,
) -> LocalFuture<'call, io::Result<()>> {
	let check = &job.planned.check;
	let can_start_python = !matches!(check.kind, Kind::Policy(_)) && !is_closed(check);
	let root = place.root.clone();
	let start_set: BTreeSet<PathBuf> = [root.clone(), root.join(&check.directory)]
		.into_iter()
		.chain(check.folder_set.iter().map(|folder| root.join(folder)))
		.collect();
	let listing = job.listing();
	let changed_list = job.ready.changed_source_list.clone();
	Box::pin(async move {
		if !can_start_python {
			return Ok(());
		}
		on_thread(move || {
			let source_list: Vec<PathBuf> = listing
				.get()
				.tree
				.iter()
				.filter(|(path, _)| path.extension().is_some_and(|end| end == SOURCE_END))
				.map(|(path, _)| root.join(path))
				.chain(changed_list.iter().map(|path| root.join(path)))
				.collect();
			if source_list.is_empty() {
				return;
			}
			remove_stale_bytecode(&source_list);
			for start in start_set {
				empty_stale_type_cache(&source_list, &start);
			}
		})
		.await
	})
}

pub(crate) fn removed_stale<'call>(
	execution: &'call Execution<'call>,
	trace: &Arc<Trace>,
) -> LocalFuture<'call, io::Result<BTreeSet<PathBuf>>> {
	let known = Arc::clone(trace);
	let root = &execution.admission.place.root;
	Box::pin(async move {
		let stale_set = on_thread(move || removed_stale_use(&known)).await?;
		Ok(stale_set
			.iter()
			.map(|path| path.strip_prefix(root).unwrap_or(path).to_path_buf())
			.collect())
	})
}
