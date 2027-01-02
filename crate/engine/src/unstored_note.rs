use std::sync::Arc;

use capture::LocalFuture;

use crate::check_job::CheckJob;
use crate::kept::stored;

pub(crate) fn remembered_cause<'call>(
	job: &'call CheckJob<'call>,
	cause: Option<String>,
) -> LocalFuture<'call, ()> {
	let store = job.run.opened.store.clone();
	let planned = Arc::clone(job.planned);
	let now = job.run.session.clock().now();
	stored(job, move || {
		planned.keep_unstored(&store, cause.as_deref().unwrap_or_default(), now)
	})
}
