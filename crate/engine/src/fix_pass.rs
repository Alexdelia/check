use std::collections::BTreeSet;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use capture::{LocalFuture, on_thread};
use pipeline::StopSignal;
use plan::{PlanState, PlannedCheck, ReadyCheck};
use proc::Session;
use rewrite::{ApplyPlace, FileChange};
use setting::Kind;
use tree::Tree;

use crate::check_run::CheckRun;
use crate::checkout_line_end::CheckoutLineEnd;
use crate::command_fix::CommandFix;
use crate::content_fix::{ContentFix, repair_subject_list};
use crate::crate_step::repaired_lock_set;
use crate::open_file::OpenFileShare;
use crate::opened::{Opened, ProjectSource};
use crate::place_reader::ContentMap;
use crate::ref_name::RefName;
use crate::repair_rule::RepairRule;
use crate::run_error::RunError;
use crate::toolchain_pass::toolchained;
use crate::toolchain_step::RefusedMap;
use crate::written::Written;
use crate::{EngineHost, RunRequest};

const DRAFT_THREAD_COUNT: u32 = 64;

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

impl FixPass<'_> {
	pub(crate) fn check_run<'call>(&'call self, opened: &'call Opened) -> CheckRun<'call> {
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
			if *self.rule != RepairRule::Worktree {
				return None;
			}
			let run = self.check_run(opened);
			let has_new_lock = repaired_lock_set(&run, repairable_list(opened)).await;
			if fix_list.is_empty() && !has_new_lock {
				run.finish().await;
				return None;
			}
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
			let disk_map = match self.rule {
				RepairRule::Index(index_file) => {
					Some(Arc::new(unmoved_map(opened, index_file.clone()).await?))
				}
				RepairRule::Never | RepairRule::Worktree => None,
			};
			let run = self.check_run(opened);
			let (_switch, stop) = StopSignal::pair();
			let fix = ContentFix {
				check_list: repairable_list(opened).collect(),
				disk_map,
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
			let written = self.written(opened, repair.change_list).await?;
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

	pub(crate) fn reopened(
		&self,
		refused_map: RefusedMap,
	) -> LocalFuture<'_, Result<Opened, RunError>> {
		Box::pin(async move {
			let source = self.source.clone();
			let request = self.request.clone();
			let opened = on_thread(move || source.reopened(&request))
				.await
				.map_err(|error| RunError::new(app::Exit::OsError, error.to_string()))??;
			Ok(Opened {
				refused_map,
				..opened
			})
		})
	}

	pub(crate) fn repaired(&self, opened: Opened) -> LocalFuture<'_, Result<Repaired, RunError>> {
		Box::pin(async move {
			let fresh = toolchained(self, opened).await?;
			let refused_map = fresh.refused_map.clone();
			let mut repaired = Repaired {
				opened: fresh,
				path_list: Vec::new(),
				warning_list: Vec::new(),
			};
			if self.is_left_alone(&repaired.opened) {
				return Ok(repaired);
			}
			let before = repaired.opened.workspace.listing.tree.clone();
			if let Some(warning_list) = self.command_fixed(&repaired.opened).await {
				repaired.warning_list.extend(warning_list);
				repaired.opened = self.reopened(refused_map.clone()).await?;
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
						repaired.opened = self.reopened(refused_map.clone()).await?;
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

	fn written<'call>(
		&'call self,
		opened: &'call Opened,
		change_list: Vec<FileChange>,
	) -> LocalFuture<'call, io::Result<Written>> {
		Box::pin(async move {
			let workspace = Arc::clone(&opened.workspace);
			let rule = self.rule.clone();
			let share = OpenFileShare::of(self.host.file_limit, DRAFT_THREAD_COUNT, false);
			let thread_count = usize::try_from(share.job_count).unwrap_or(1);
			on_thread(move || {
				let settled_list = match &workspace.git {
					Some(git) => CheckoutLineEnd {
						git,
						index_file: rule.index_file(),
						is_index_repair: matches!(rule, RepairRule::Index(_)),
					}
					.applied(change_list)
					.map_err(io::Error::other)?,
					None => change_list,
				};
				let place = ApplyPlace {
					ledger: &workspace.repository.draft(),
					root: &workspace.root,
					thread_count,
				};
				Ok(Written::of(settled_list, place))
			})
			.await?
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
		.filter(|(planned, _)| !opened.refused_map.contains_key(&planned.check.name))
		.filter(|(_, ready)| !(ready.run_list.is_empty() && ready.failed_list.is_empty()))
}

fn unmoved_map(
	opened: &Opened,
	index_file: Option<PathBuf>,
) -> LocalFuture<'_, io::Result<ContentMap>> {
	Box::pin(async move {
		let path_set: BTreeSet<PathBuf> = repairable_list(opened)
			.flat_map(|(planned, ready)| repair_subject_list(planned, ready))
			.filter_map(|subject| subject.path().map(Path::to_path_buf))
			.collect();
		let path_list: Vec<PathBuf> = path_set.into_iter().collect();
		let workspace = Arc::clone(&opened.workspace);
		on_thread(move || {
			workspace.git.as_ref().map_or_else(
				|| Ok(ContentMap::new()),
				|git| {
					git.unmoved_map(index_file.as_deref(), &workspace.listing.tree, &path_list)
						.map_err(io::Error::other)
				},
			)
		})
		.await?
	})
}
