use std::fs;
use std::io;

use capture::LocalFuture;
use workspace::{Target, Workspace};

use crate::attempt::{ATTEMPT_LIMIT, TraceWish};
use crate::check_end::CheckEnd;
use crate::check_job::CheckJob;
use crate::shared_package::{breakage, broken_end};
use crate::tracing::watch_memory;
use crate::workplace::{PlaceKind, Workplace};

const HEAD_FILE_LIST: [(&str, &str); 3] = [
	("CHERRY_PICK_HEAD", "cherry-pick"),
	("MERGE_HEAD", "merge"),
	("REVERT_HEAD", "revert"),
];
const KEPT_BESIDE: &str = "git stash store $(git stash create) && git restore :/, commit, \
	then git restore --source=stash :/";
const RELEASE_FILE: &str = "/proc/sys/kernel/osrelease";
const STASH: &str = "git stash push --include-untracked, then git stash pop --index";
const STASH_THE_REST: &str =
	"git stash push --keep-index --include-untracked, commit, then git stash pop";

#[derive(Debug)]
pub(crate) enum UnwatchedPlace {
	Any,
	Refused(Box<CheckEnd>),
	Worktree(Box<Workplace>),
}

pub(crate) struct Separation<'run> {
	pub cause: &'run str,
	pub edit_count: usize,
	pub label: &'run str,
	pub name: &'run str,
}

impl Separation<'_> {
	pub(crate) fn message(&self) -> String {
		let Self {
			cause,
			edit_count,
			label,
			name,
		} = self;
		let edit = match edit_count {
			0 => "files change while it runs".to_owned(),
			1 => "1 edit is not in the commit".to_owned(),
			count => format!("{count} edits are not in the commit"),
		};
		format!(
			"not judged: {name} needs {label}, {edit}, and {who} cannot keep them apart",
			who = separator(cause)
		)
	}
}

pub(crate) fn unwatched_place<'call>(
	job: &'call CheckJob<'call>,
) -> LocalFuture<'call, io::Result<UnwatchedPlace>> {
	Box::pin(async move {
		let workspace = &job.run.opened.workspace;
		let environment = &job.ready.environment;
		if workspace.is_worktree() || !environment.follows_import {
			return Ok(UnwatchedPlace::Any);
		}
		let Some(cause) = obstacle(job).await else {
			return Ok(UnwatchedPlace::Any);
		};
		let listed = job.run.session.clock().now();
		let listing = job
			.run
			.place
			.listing_after(job.run, PlaceKind::Worktree, job.run.ticket())
			.await?;
		if workspace.is_judged_tree(&listing) && job.attempt.return_count < ATTEMPT_LIMIT {
			let place = Workplace::stand_in(workspace, listed, listing);
			return Ok(UnwatchedPlace::Worktree(Box::new(place)));
		}
		let separation = Separation {
			cause: &cause,
			edit_count: listing.tree.difference(&workspace.listing.tree).len(),
			label: environment.shared.label().unwrap_or("its packages"),
			name: &job.planned.check.name,
		};
		let end = broken_end(breakage(
			separation.message(),
			separation_help(unfinished(workspace), &workspace.target),
		));
		Ok(UnwatchedPlace::Refused(Box::new(end)))
	})
}

fn kernel_name() -> Option<String> {
	let text = fs::read_to_string(RELEASE_FILE).ok()?;
	let mut part_iter = text.split('.');
	let major = part_iter.next()?;
	let minor = part_iter.next()?;
	Some(format!("kernel {major}.{minor}"))
}

fn obstacle<'call>(job: &'call CheckJob<'call>) -> LocalFuture<'call, Option<String>> {
	Box::pin(async move {
		if job.attempt.trace == TraceWish::Never {
			let change = job.attempt.change.as_ref();
			return Some(change.map_or_else(String::new, |known| known.cause.clone()));
		}
		if let Some(reason) = job.run.trace_refusal().await {
			return Some(reason);
		}
		if let Some(cause) = watch_memory(job).await.obstacle() {
			return Some(cause.to_owned());
		}
		job.run.supervisor().await.err()
	})
}

pub(crate) fn separation_help(unfinished: Option<&str>, target: &Target) -> String {
	match (unfinished, target) {
		(Some(action), Target::Commit(_)) => format!("commit the {action} first"),
		(Some(_), _) => KEPT_BESIDE.to_owned(),
		(None, Target::Commit(_)) => STASH.to_owned(),
		(None, _) => STASH_THE_REST.to_owned(),
	}
}

fn separator(cause: &str) -> String {
	if cause == trace::Reason::Kernel.to_string()
		&& let Some(name) = kernel_name()
	{
		return name;
	}
	if cause.is_empty() {
		"a run without a trace".to_owned()
	} else {
		format!("a run without a trace ({cause})")
	}
}

fn unfinished(workspace: &Workspace) -> Option<&'static str> {
	let folder = workspace.git.as_ref()?.git_dir();
	HEAD_FILE_LIST
		.iter()
		.find(|(file, _)| folder.join(file).is_file())
		.map(|(_, action)| *action)
}
