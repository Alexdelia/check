use std::io;
use std::sync::Arc;

use capture::{LocalFuture, on_thread};
use jiff::Timestamp;
use plan::{PlanState, PlannedCheck};
use verdict::VerdictStore;

use crate::check_run::CheckRun;

pub(crate) fn remember_outside<'run>(run: &'run CheckRun<'run>) -> LocalFuture<'run, ()> {
	Box::pin(async move {
		let planned_list = run.opened.check_list.clone();
		let store = run.opened.store.clone();
		let now = run.session.clock().now();
		let written = on_thread(move || remembered(&planned_list, &store, now))
			.await
			.flatten();
		if let Err(error) = written {
			run.warn_cache(&error);
		}
	})
}

fn remembered(
	planned_list: &[Arc<PlannedCheck>],
	store: &VerdictStore,
	now: Timestamp,
) -> io::Result<()> {
	for planned in planned_list {
		if let PlanState::Ready(ready) = &planned.state {
			ready.outside.begin(store, now)?;
			if ready.run_list.is_empty() && ready.failed_list.is_empty() {
				ready.outside.settle(store, now)?;
			}
		}
	}
	Ok(())
}
