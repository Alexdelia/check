use std::io;

use capture::{LocalFuture, on_thread};
use environment::PackageState;
use verdict::Breakage;

use crate::check_end::{CheckEnd, Verdict};
use crate::check_job::CheckJob;
use crate::execution::Execution;
use crate::workplace::Workplace;

pub(crate) fn changed_package<'call>(
	job: &'call CheckJob<'call>,
	execution: &'call Execution<'call>,
) -> LocalFuture<'call, io::Result<Option<Breakage>>> {
	Box::pin(async move {
		let Some(before) = execution.prepared.package_state.clone() else {
			return Ok(None);
		};
		let shared = job.ready.environment.shared.clone();
		let snapshot = execution.admission.place.root.clone();
		let change =
			on_thread(move || shared.change(&before).or_else(|| shared.copied(&snapshot))).await?;
		Ok(change.map(|found| breakage(found.message, found.help)))
	})
}

fn moved_package<'call>(
	job: &'call CheckJob<'call>,
) -> LocalFuture<'call, io::Result<Option<String>>> {
	Box::pin(async move {
		let environment = job.ready.environment.clone();
		let now = job.run.session.clock().now();
		let store = job.run.opened.store.clone();
		on_thread(move || environment.moved_package(now, store.store())).await
	})
}

pub(crate) fn moved_refusal<'call>(
	job: &'call CheckJob<'call>,
	execution: &'call Execution<'call>,
) -> LocalFuture<'call, Option<String>> {
	Box::pin(async move {
		if execution.flow.refusal().is_none() {
			let found = moved_package(job).await.map(|moved| {
				moved.map(|label| format!("packages of {label} changed during the run"))
			});
			refuse(execution, found);
		}
		execution.flow.refusal()
	})
}

pub(crate) fn package_refusal<'call>(
	job: &'call CheckJob<'call>,
	execution: &'call Execution<'call>,
) -> LocalFuture<'call, Option<String>> {
	Box::pin(async move {
		if execution.flow.refusal().is_none() {
			let found = changed_package(job, execution)
				.await
				.map(|found| found.map(|breakage| breakage.message));
			refuse(execution, found);
		}
		moved_refusal(job, execution).await
	})
}

pub(crate) fn package_state<'call>(
	job: &'call CheckJob<'call>,
	place: &'call Workplace,
) -> LocalFuture<'call, io::Result<Option<PackageState>>> {
	Box::pin(async move {
		if !place.is_snapshot() {
			return Ok(None);
		}
		let shared = job.ready.environment.shared.clone();
		on_thread(move || shared.state()).await.map(Some)
	})
}

fn refuse(execution: &Execution<'_>, found: io::Result<Option<String>>) {
	let refusal =
		found.unwrap_or_else(|error| Some(format!("the packages it used cannot be read: {error}")));
	if let Some(text) = refusal {
		execution.flow.refuse(text);
	}
}

pub(crate) fn refused_package<'call>(
	job: &'call CheckJob<'call>,
	place: &'call Workplace,
) -> LocalFuture<'call, io::Result<Option<CheckEnd>>> {
	Box::pin(async move {
		if !place.is_snapshot() {
			return Ok(None);
		}
		let refusal = job.ready.environment.shared.installation();
		Ok(refusal.map(|message| broken_end(breakage(message, installation_help(job)))))
	})
}

pub(crate) const fn breakage(message: String, help: String) -> Breakage {
	Breakage {
		help: Some(help),
		message,
		missing_program: None,
	}
}

pub(crate) const fn broken_end(breakage: Breakage) -> CheckEnd {
	CheckEnd::new(Verdict::Broken(breakage))
}

fn installation_help(job: &CheckJob<'_>) -> String {
	format!(
		"take the install out of the command, or [check.{name}] stage = \"manual\"",
		name = job.planned.check.name
	)
}
