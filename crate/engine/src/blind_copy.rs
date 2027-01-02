use std::path::PathBuf;
use std::sync::Arc;

use capture::{LocalFuture, on_thread};
use plan::{OutwardDifference, outward_difference};

use crate::check_job::CheckJob;
use crate::workplace::Workplace;

const HISTORY_MESSAGE: &str =
	"it reads git history, which its copy of the files does not have: result not stored";

pub(crate) fn blind_text<'call>(
	job: &'call CheckJob<'call>,
	place: &'call Workplace,
) -> LocalFuture<'call, Option<String>> {
	Box::pin(async move {
		if !place.is_snapshot() {
			return None;
		}
		if job.ready.reads_history {
			return Some(HISTORY_MESSAGE.to_owned());
		}
		let planned = Arc::clone(job.planned);
		let worktree: PathBuf = job.run.opened.workspace.root.clone();
		let root = place.root.clone();
		on_thread(move || outward_difference(&planned, &worktree, &root))
			.await
			.flatten()
			.map_or_else(
				|error| Some(format!("{error}: result not stored")),
				|found| found.as_ref().map(difference_text),
			)
	})
}

fn difference_text(difference: &OutwardDifference) -> String {
	match difference {
		OutwardDifference::Lost(path) => format!(
			"its copy of the files does not see {path}: result not stored",
			path = path.display()
		),
		OutwardDifference::Seen(path) => format!(
			"its copy of the files sees {path}, the repository does not: result not stored",
			path = path.display()
		),
	}
}
