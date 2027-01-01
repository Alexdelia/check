use std::io;
use std::path::PathBuf;

use capture::{LocalFuture, on_thread};
use setting::{Kind, is_closed};

use crate::check_job::CheckJob;
use crate::stale_bytecode::remove_stale_bytecode;
use crate::stale_type_cache::empty_stale_type_cache;
use crate::workplace::Workplace;

const SOURCE_END: &str = "py";

pub(crate) fn remove_stale<'call>(
	job: &'call CheckJob<'call>,
	place: &'call Workplace,
) -> LocalFuture<'call, io::Result<()>> {
	let check = &job.planned.check;
	let can_start_python = !matches!(check.kind, Kind::Policy(_)) && !is_closed(check);
	let root = place.root.clone();
	let directory = root.join(&check.directory);
	let listing = job.listing();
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
				.collect();
			if source_list.is_empty() {
				return;
			}
			remove_stale_bytecode(&source_list);
			empty_stale_type_cache(&source_list, &root);
			if directory != root {
				empty_stale_type_cache(&source_list, &directory);
			}
		})
		.await
	})
}
