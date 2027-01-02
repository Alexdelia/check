use std::collections::BTreeSet;
use std::path::PathBuf;

use capture::LocalFuture;

use crate::check_job::CheckJob;
use crate::kept::stored;
use crate::movement::Movement;
use crate::writer::Writer;
use crate::writer_memory::WriterMemory;

pub(crate) fn remembered_change<'call>(
	job: &'call CheckJob<'call>,
	movement: &'call Movement,
	path_set: &'call BTreeSet<PathBuf>,
) -> LocalFuture<'call, ()> {
	Box::pin(async move {
		let known_set = job.planned.own_change_set();
		let still_set: BTreeSet<PathBuf> = known_set
			.iter()
			.filter(|path| !job.run.opened.is_forced || movement.written_set.contains(*path))
			.chain(path_set)
			.cloned()
			.collect();
		let Some(key) = job
			.planned
			.own_change_key()
			.filter(|_| still_set != *known_set)
		else {
			return;
		};
		let store = job.run.opened.store.clone();
		stored(job, move || store.keep_path_set(&key, &still_set)).await;
	})
}

pub(crate) fn remembered_writer<'call>(
	job: &'call CheckJob<'call>,
	movement: &'call Movement,
	writer: &'call Writer,
) -> LocalFuture<'call, ()> {
	Box::pin(async move {
		let known = &movement.memory;
		let still_replaced = known.replaced_set.intersection(&movement.written_set);
		let found_replaced = writer.replaced_set.intersection(&movement.touched_set);
		let memory = WriterMemory {
			folder_set: movement
				.stirred_set
				.iter()
				.filter(|folder| {
					known.folder_set.contains(*folder) || job.attempt.stirred_set.contains(*folder)
				})
				.cloned()
				.collect(),
			replaced_set: still_replaced.chain(found_replaced).cloned().collect(),
		};
		let is_forced = job.run.opened.is_forced;
		if memory == *known && !is_forced {
			return;
		}
		let store = job.run.opened.store.clone();
		let identity = job.ready.identity;
		stored(job, move || memory.keep(&store, &identity)).await;
	})
}
