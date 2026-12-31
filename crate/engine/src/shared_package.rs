use std::io;
use std::sync::Arc;

use capture::{LocalFuture, on_thread};
use environment::PackageState;
use verdict::Breakage;
use workspace::{Target, Workspace};

use crate::check_end::{CheckEnd, Verdict};
use crate::check_job::CheckJob;
use crate::execution::Execution;
use crate::imported_source::ForeignCode;
use crate::workplace::Workplace;

const HEAD_FILE_LIST: [(&str, &str); 3] = [
	("CHERRY_PICK_HEAD", "cherry-pick"),
	("MERGE_HEAD", "merge"),
	("REVERT_HEAD", "revert"),
];
const STASH: &str = "git stash push --include-untracked, then git stash pop --index";

pub(crate) fn changed_package<'call>(
	job: &'call CheckJob<'call>,
	execution: &'call Execution<'call>,
) -> LocalFuture<'call, io::Result<Option<CheckEnd>>> {
	Box::pin(async move {
		let Some(before) = execution.prepared.package_state.clone() else {
			return Ok(None);
		};
		let shared = job.ready.environment.shared.clone();
		let snapshot = execution.admission.place.root.clone();
		let change =
			on_thread(move || shared.change(&before).or_else(|| shared.copied(&snapshot))).await?;
		if let Some(found) = change {
			return Ok(Some(broken(found.message, found.help)));
		}
		foreign_code(job).await
	})
}

fn foreign_code<'call>(
	job: &'call CheckJob<'call>,
) -> LocalFuture<'call, io::Result<Option<CheckEnd>>> {
	Box::pin(async move {
		let ended = job.run.ticket();
		let shared = job.ready.environment.shared.clone();
		let imported_list = on_thread(move || shared.imported_list()).await?;
		if imported_list.is_empty() {
			return Ok(None);
		}
		let known = Arc::clone(&job.run.opened.workspace);
		let disk = job
			.run
			.disk
			.after(ended, move || known.disk().map_err(io::Error::other))
			.await?;
		let workspace = Arc::clone(&job.run.opened.workspace);
		on_thread(move || {
			ForeignCode::find(imported_list, &workspace.listing.tree, &disk)
				.map(|foreign| broken(foreign.message(), foreign_help(&foreign, &workspace)))
		})
		.await
	})
}

pub(crate) fn moved_package<'call>(
	job: &'call CheckJob<'call>,
) -> LocalFuture<'call, io::Result<Option<String>>> {
	Box::pin(async move {
		let environment = job.ready.environment.clone();
		let now = job.run.session.clock().now();
		let store = job.run.opened.store.clone();
		on_thread(move || environment.moved_package(now, store.store())).await
	})
}

pub(crate) fn package_state<'call>(
	job: &'call CheckJob<'call>,
	place: &'call Workplace,
) -> LocalFuture<'call, io::Result<Option<PackageState>>> {
	Box::pin(async move {
		if !place.is_snapshot {
			return Ok(None);
		}
		let shared = job.ready.environment.shared.clone();
		on_thread(move || shared.state()).await.map(Some)
	})
}

pub(crate) fn refused_package<'call>(
	job: &'call CheckJob<'call>,
	place: &'call Workplace,
) -> LocalFuture<'call, io::Result<Option<CheckEnd>>> {
	Box::pin(async move {
		if !place.is_snapshot {
			return Ok(None);
		}
		if let Some(message) = job.ready.environment.shared.installation() {
			return Ok(Some(broken(message, installation_help(job))));
		}
		foreign_code(job).await
	})
}

const fn broken(message: String, help: String) -> CheckEnd {
	CheckEnd::new(Verdict::Broken(Breakage {
		help: Some(help),
		message,
		missing_program: None,
	}))
}

fn foreign_help(foreign: &ForeignCode, workspace: &Workspace) -> String {
	if !matches!(workspace.target, Target::Commit(_)) {
		return foreign.help();
	}
	unfinished(workspace).map_or_else(
		|| STASH.to_owned(),
		|action| format!("commit the {action} first"),
	)
}

fn installation_help(job: &CheckJob<'_>) -> String {
	format!(
		"take the install out of the command, or [check.{name}] stage = \"manual\"",
		name = job.planned.check.name
	)
}

fn unfinished(workspace: &Workspace) -> Option<&'static str> {
	let folder = workspace.git.as_ref()?.git_dir();
	HEAD_FILE_LIST
		.iter()
		.find(|(file, _)| folder.join(file).is_file())
		.map(|(_, action)| *action)
}
