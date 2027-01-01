use std::collections::BTreeSet;
use std::io;
use std::path::PathBuf;
use std::sync::Arc;

use capture::{LocalFuture, on_thread};

use crate::attempt::TraceWish;
use crate::cargo_folder::cargo_folder;
use crate::check_job::CheckJob;
use crate::execution::Execution;
use crate::movement::Movement;
use crate::tracing::{RunTrace, can_trace};
use crate::workplace::PlaceKind;
use crate::writer::{Suspicion, Witness, Writer};

pub(crate) struct WriterSearch<'run> {
	pub before_set: &'run BTreeSet<PathBuf>,
	pub execution: &'run Execution<'run>,
	pub job: &'run CheckJob<'run>,
	pub known: &'run Writer,
	pub movement: &'run Movement,
	pub trace: &'run io::Result<RunTrace>,
}

impl WriterSearch<'_> {
	fn suspicion(&self, witness: &Witness) -> Suspicion {
		let movement = self.movement;
		let mut path_set: BTreeSet<PathBuf> = [
			&movement.changed_set,
			&movement.moved_set,
			&movement.touched_set,
			self.before_set,
		]
		.into_iter()
		.flatten()
		.cloned()
		.collect();
		if matches!(witness, Witness::OwnPlace) {
			path_set.retain(|path| {
				movement.changed_set.contains(path) || movement.written_set.contains(path)
			});
		}
		Suspicion {
			before: self.before_set.clone(),
			now: movement.changed_set.clone(),
			path_set,
		}
	}

	fn witness(&self) -> Witness {
		let admission = self.execution.admission;
		if admission.place.kind == PlaceKind::Snapshot && admission.visit.was_alone() {
			return Witness::OwnPlace;
		}
		match self.trace {
			Ok(RunTrace::Traced(known)) => Witness::Trace {
				is_whole: self.job.planned.check.recorded || does_all_again(self.job),
				root: admission.place.root.clone(),
				trace: Arc::clone(known),
			},
			Ok(RunTrace::Refused | RunTrace::Unasked | RunTrace::Without(_)) | Err(_) => {
				Witness::Nobody
			}
		}
	}

	pub(crate) fn writer(&self) -> LocalFuture<'_, io::Result<Writer>> {
		Box::pin(async move {
			let witness = self.witness();
			let suspicion = self.suspicion(&witness);
			let mut found = on_thread(move || witness.writer(&suspicion)).await?;
			if self.job.planned.check.recorded {
				found.replaced_set.clone_from(&found.own_set);
			}
			Ok(found.beside(&Writer {
				is_settled: false,
				..self.known.clone()
			}))
		})
	}
}

pub(crate) fn can_prove<'call>(
	job: &'call CheckJob<'call>,
	execution: &'call Execution<'call>,
	movement: &'call Movement,
) -> LocalFuture<'call, bool> {
	Box::pin(async move {
		let is_quiet = movement.changed_set.is_empty() && job.attempt.changed_set.is_empty();
		if execution.admission.place.kind == PlaceKind::Snapshot {
			return true;
		}
		let is_asked = !is_quiet || job.attempt.is_last();
		is_asked
			&& does_all_again(job)
			&& job.attempt.trace != TraceWish::Never
			&& can_trace(job, execution).await
	})
}

fn does_all_again(job: &CheckJob<'_>) -> bool {
	cargo_folder(&job.planned.check).is_none()
}
