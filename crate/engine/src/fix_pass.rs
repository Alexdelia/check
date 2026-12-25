use std::collections::BTreeSet;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use capture::{LocalFuture, on_thread};
use pipeline::StopSignal;
use plan::{PlanState, PlannedCheck, ReadyCheck};
use proc::Session;
use rewrite::sweep;
use setting::Kind;
use tree::Tree;
use workspace::Workspace;

use crate::check_run::CheckRun;
use crate::command_fix::CommandFix;
use crate::content_fix::ContentFix;
use crate::opened::{Opened, ProjectSource};
use crate::ref_name::RefName;
use crate::run_error::RunError;
use crate::written::Written;
use crate::{EngineHost, RunRequest};

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum RepairRule {
	Index(Option<PathBuf>),
	Never,
	Worktree,
}

pub(crate) struct FixPass<'run> {
	pub folder_parent: &'run Path,
	pub host: &'run EngineHost<'run>,
	pub request: &'run RunRequest,
	pub rule: &'run RepairRule,
	pub session: &'run Session<'run>,
	pub source: &'run ProjectSource,
}

#[derive(Debug)]
pub(crate) struct Repaired {
	pub opened: Opened,
	pub path_list: Vec<PathBuf>,
	pub warning_list: Vec<String>,
}

impl RepairRule {
	pub(crate) const fn tells_all(&self) -> bool {
		matches!(self, Self::Index(_))
	}
}

impl FixPass<'_> {
	fn check_run<'call>(&'call self, opened: &'call Opened) -> CheckRun<'call> {
		CheckRun::new(
			self.session,
			self.host,
			opened,
			self.request.run,
			self.folder_parent.to_path_buf(),
			RefName::default(),
		)
	}

	fn command_fixed<'call>(
		&'call self,
		opened: &'call Opened,
	) -> LocalFuture<'call, Option<Vec<String>>> {
		Box::pin(async move {
			let fix_list: Vec<_> = repairable_list(opened)
				.filter(
					|(planned, _)| matches!(&planned.check.kind, Kind::Command(command) if command.fix.is_some()),
				)
				.collect();
			if fix_list.is_empty() || *self.rule != RepairRule::Worktree {
				return None;
			}
			let run = self.check_run(opened);
			let (_switch, stop) = StopSignal::pair();
			let mut warning_list = Vec::new();
			for (planned, ready) in fix_list {
				if self.session.proceed().is_err() {
					break;
				}
				let fix = CommandFix {
					planned,
					ready,
					run: &run,
					stop: &stop,
				};
				warning_list.extend(fix.performed().await);
			}
			run.finish().await;
			Some(warning_list)
		})
	}

	fn content_fixed<'call>(
		&'call self,
		opened: &'call Opened,
	) -> LocalFuture<'call, io::Result<Written>> {
		Box::pin(async move {
			let allowed_set = match self.rule {
				RepairRule::Index(_) => Some(same_on_disk(&opened.workspace).await?),
				RepairRule::Never | RepairRule::Worktree => None,
			};
			let run = self.check_run(opened);
			let (_switch, stop) = StopSignal::pair();
			let fix = ContentFix {
				allowed_set: allowed_set.as_ref(),
				check_list: repairable_list(opened).collect(),
				run: &run,
				stop: &stop,
			};
			let repair = fix.performed().await?;
			run.finish().await;
			let mut warning_list: Vec<String> = repair
				.unsettled_list
				.iter()
				.map(|unsettled| {
					format!(
						"{path}: {message}",
						message = unsettled.message(),
						path = unsettled.path.display()
					)
				})
				.collect();
			let root = opened.workspace.root.clone();
			let written = on_thread(move || Written::of(repair.change_list, &root)).await?;
			warning_list.extend(written.warning_list);
			Ok(Written {
				warning_list,
				..written
			})
		})
	}

	fn is_left_alone(&self, opened: &Opened) -> bool {
		match self.rule {
			RepairRule::Index(_) => !opened.workspace.project.hook.fix,
			RepairRule::Never => true,
			RepairRule::Worktree => false,
		}
	}

	fn reopened(&self) -> LocalFuture<'_, Result<Opened, RunError>> {
		Box::pin(async move {
			let source = self.source.clone();
			let request = self.request.clone();
			on_thread(move || source.reopened(&request))
				.await
				.map_err(|error| RunError::new(app::Exit::OsError, error.to_string()))?
		})
	}

	pub(crate) fn repaired(&self, opened: Opened) -> LocalFuture<'_, Result<Repaired, RunError>> {
		Box::pin(async move {
			let mut repaired = Repaired {
				opened,
				path_list: Vec::new(),
				warning_list: Vec::new(),
			};
			if self.is_left_alone(&repaired.opened) {
				return Ok(repaired);
			}
			let before = repaired.opened.workspace.listing.tree.clone();
			sweep_draft(&repaired.opened);
			if let Some(warning_list) = self.command_fixed(&repaired.opened).await {
				repaired.warning_list.extend(warning_list);
				repaired.opened = self.reopened().await?;
			}
			if self.session.proceed().is_err() {
				return Ok(repaired);
			}
			match self.content_fixed(&repaired.opened).await {
				Ok(written) => {
					repaired.path_list = written.path_list();
					if !written.change_list.is_empty() {
						let staged = self.staged(&repaired.opened, &written).await;
						repaired.warning_list.extend(staged);
						repaired.opened = self.reopened().await?;
					}
					repaired.warning_list.extend(written.warning_list);
				}
				Err(error) => repaired
					.warning_list
					.push(format!("cannot repair the files: {error}")),
			}
			if *self.rule == RepairRule::Worktree {
				repaired.path_list = changed_list(&before, &repaired.opened.workspace.listing.tree);
			}
			Ok(repaired)
		})
	}

	fn staged<'call>(
		&'call self,
		opened: &'call Opened,
		written: &'call Written,
	) -> LocalFuture<'call, Option<String>> {
		Box::pin(async move {
			let RepairRule::Index(index_file) = self.rule else {
				return None;
			};
			written
				.staged(&opened.workspace, index_file.as_deref())
				.await
				.err()
				.map(|error| format!("repaired files are not staged: {error}"))
		})
	}
}

fn changed_list(before: &Tree, after: &Tree) -> Vec<PathBuf> {
	after
		.difference(before)
		.into_iter()
		.filter(|path| {
			after.get(path).map(|entry| entry.id) != before.get(path).map(|entry| entry.id)
		})
		.collect()
}

fn repairable_list(opened: &Opened) -> impl Iterator<Item = (&Arc<PlannedCheck>, &ReadyCheck)> {
	opened
		.check_list
		.iter()
		.filter_map(|planned| match &planned.state {
			PlanState::Ready(ready) => Some((planned, &**ready)),
			PlanState::Blocked(_) | PlanState::Skipped(_) => None,
		})
		.filter(|(_, ready)| !(ready.run_list.is_empty() && ready.failed_list.is_empty()))
}

fn sweep_draft(opened: &Opened) {
	let workspace = &opened.workspace;
	let folder_set: BTreeSet<PathBuf> = workspace
		.listing
		.tree
		.iter()
		.filter_map(|(path, _)| path.parent().map(|folder| workspace.root.join(folder)))
		.collect();
	for folder in folder_set {
		sweep(&folder);
	}
}

fn same_on_disk(workspace: &Arc<Workspace>) -> LocalFuture<'_, io::Result<BTreeSet<PathBuf>>> {
	Box::pin(async move {
		let known = Arc::clone(workspace);
		on_thread(move || {
			let disk = known.disk().map_err(io::Error::other)?;
			Ok(known
				.listing
				.tree
				.iter()
				.filter(|(path, entry)| disk.tree.get(path) == Some(*entry))
				.map(|(path, _)| path.to_path_buf())
				.collect())
		})
		.await?
	})
}
