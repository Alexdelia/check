use std::collections::BTreeSet;
use std::io;
use std::path::PathBuf;
use std::sync::Arc;

use capture::{LocalFuture, on_thread};
use jiff::Timestamp;
use plan::PlannedCheck;
use tree::WorktreeListing;
use verdict::Subject;

use crate::check_job::CheckJob;
use crate::check_run::CheckRun;
use crate::comparison::Comparison;
use crate::execution::Execution;
use crate::folder_watch::FolderWatch;
use crate::input_stamp::InputStamp;
use crate::workplace::Workplace;
use crate::writer_memory::WriterMemory;

#[derive(Clone, Debug, Default)]
pub(crate) struct Movement {
	pub changed_set: BTreeSet<PathBuf>,
	pub listing: Arc<WorktreeListing>,
	pub memory: WriterMemory,
	pub moved_set: BTreeSet<PathBuf>,
	pub moved_unit_set: BTreeSet<Subject>,
	pub stirred_set: BTreeSet<PathBuf>,
	pub touched_set: BTreeSet<PathBuf>,
	pub touched_unit_set: BTreeSet<Subject>,
	pub unexplained_folder_set: BTreeSet<PathBuf>,
	pub written_set: BTreeSet<PathBuf>,
}

pub(crate) struct Watch<'run> {
	pub before: &'run Arc<InputStamp>,
	pub folder: &'run Arc<FolderWatch>,
	pub known_folder_set: &'run BTreeSet<PathBuf>,
	pub place: &'run Workplace,
	pub planned: &'run Arc<PlannedCheck>,
	pub run: &'run CheckRun<'run>,
	pub started: Option<Timestamp>,
	pub was_alone: bool,
}

impl Movement {
	pub(crate) fn doubtful_unit_set(&self) -> BTreeSet<Subject> {
		self.moved_unit_set
			.union(&self.touched_unit_set)
			.cloned()
			.collect()
	}

	pub(crate) fn is_quiet(&self) -> bool {
		self.moved_unit_set.is_empty()
			&& self.touched_set.is_empty()
			&& self.unexplained_folder_set.is_empty()
	}

	pub(crate) fn unexplained_set(&self) -> BTreeSet<PathBuf> {
		self.changed_set
			.difference(&self.moved_set)
			.cloned()
			.collect()
	}
}

impl<'run> Watch<'run> {
	pub(crate) fn movement(&self) -> LocalFuture<'_, io::Result<Movement>> {
		Box::pin(async move {
			let ended = self.run.ticket();
			let before = Arc::clone(self.before);
			let folder = Arc::clone(self.folder);
			let root = self.place.root.clone();
			let (written_set, stir) =
				on_thread(move || (before.written_set(&root), folder.stir(&root))).await?;
			let after = self
				.run
				.place
				.listing_after(self.run, self.place.kind, ended)
				.await?;
			let comparison = Comparison {
				after,
				before: self.place.listing.clone(),
				kind: self.place.kind,
				known_folder_set: self.known_folder_set.clone(),
				now: self.run.session.clock().now(),
				planned: Arc::clone(self.planned),
				root: self.place.root.clone(),
				snapshot: self.run.place.known_snapshot(self.place.kind),
				stamp: Arc::clone(self.before),
				started: self.started,
				stir,
				store: (!self.run.opened.is_forced).then(|| self.run.opened.store.clone()),
				was_alone: self.was_alone,
				workspace: Arc::clone(&self.run.opened.workspace),
				written_set,
			};
			on_thread(move || comparison.movement()).await?
		})
	}

	pub(crate) fn of(job: &'run CheckJob<'run>, execution: &'run Execution<'run>) -> Self {
		Self {
			before: &execution.prepared.stamp,
			folder: &execution.prepared.folder_watch,
			known_folder_set: &job.attempt.stirred_set,
			place: &execution.admission.place,
			planned: job.planned,
			run: job.run,
			started: job.is_writer().then_some(execution.prepared.started),
			was_alone: execution.admission.visit.was_alone(),
		}
	}
}
