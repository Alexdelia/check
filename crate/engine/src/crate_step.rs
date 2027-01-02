use std::ffi::{OsStr, OsString};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use capture::LocalFuture;
use finding::Finding;
use plan::{PlanState, PlannedCheck, ReadyCheck};
use rust::{CargoSetting, CrateRequest, CrateSetEnd, DOWNLOAD, prepared_crate_set};

use crate::attempt::{Attempt, AttemptEnd};
use crate::cargo_folder::cargo_folder;
use crate::cargo_word::CargoWord;
use crate::check_end::{CheckEnd, Warning};
use crate::check_job::CheckJob;
use crate::check_run::CheckRun;
use crate::prepare_lane::PrepareLane;
use crate::prepare_step::{PrepareEnd, PrepareStep};
use crate::renewal::renewed_at_once;
use crate::workplace::Workplace;

const LOCK: &str = "Cargo.lock";
const MANIFEST: &str = "Cargo.toml";
const NAME: &str = "crate";
const OFFLINE: (&str, &str) = ("CARGO_NET_OFFLINE", "true");
const WRAPPER: &str = "RUSTC_WRAPPER";

pub(crate) struct CrateStep<'run> {
	pub check_folder_root: PathBuf,
	pub is_repair: bool,
	pub place: &'run Workplace,
	pub planned: &'run Arc<PlannedCheck>,
	pub run: &'run CheckRun<'run>,
}

impl<'run> CrateStep<'run> {
	fn behind(&self, lock: &Path) -> PrepareEnd {
		let folder = lock.parent().unwrap_or(lock);
		let touched = self
			.run
			.opened
			.scope
			.touched_set
			.iter()
			.find(|path| path.ends_with(MANIFEST) && path.starts_with(folder))
			.cloned()
			.unwrap_or_else(|| folder.join(MANIFEST));
		let message = format!("behind {manifest}", manifest = touched.display());
		PrepareEnd::Failed(
			Finding {
				is_repairable: true,
				..Finding::error(message).at(lock)
			},
			format!("{lock} is behind", lock = lock.display()),
		)
	}

	fn candidate_list(&self) -> Vec<PathBuf> {
		self.planned
			.check
			.directory
			.ancestors()
			.map(|folder| folder.join(LOCK))
			.collect()
	}

	fn end(&self, found: CrateSetEnd, has_changed: bool) -> PrepareEnd {
		match found {
			CrateSetEnd::Behind => {
				let lock = self.tracked_lock().unwrap_or_else(|| LOCK.into());
				self.behind(&lock)
			}
			CrateSetEnd::Ready if has_changed => PrepareEnd::Changed,
			CrateSetEnd::Ready => PrepareEnd::Ready,
			CrateSetEnd::Stopped => PrepareEnd::Stopped,
			CrateSetEnd::Unavailable(cause) => {
				self.tell_absent(&cause);
				PrepareEnd::Refused("no crates".to_owned())
			}
			CrateSetEnd::Unread => PrepareEnd::Left,
		}
	}

	pub(crate) fn of(
		run: &'run CheckRun<'run>,
		planned: &'run Arc<PlannedCheck>,
		place: &'run Workplace,
	) -> Option<Self> {
		cargo_folder(&planned.check).is_some().then(|| Self {
			check_folder_root: place.root.join(&planned.check.directory),
			is_repair: false,
			place,
			planned,
			run,
		})
	}

	fn tell_absent(&self, cause: &str) {
		let help = if self.run.opened.is_offline {
			"check, without --offline"
		} else {
			"check, when the network is back"
		};
		let name = self.tracked_lock().unwrap_or_else(|| LOCK.into());
		self.run.tell_error(&Warning {
			help: Some(help.to_owned()),
			..Warning::new(format!(
				"cannot download the crates of {name}: {cause}",
				name = name.display()
			))
		});
	}

	fn tracked_lock(&self) -> Option<PathBuf> {
		let listing = self.place.listing.get();
		self.candidate_list()
			.into_iter()
			.find(|path| listing.tree.contains(path))
			.filter(|path| !listing.untracked_set.contains(path))
	}

	fn variable_list(&self) -> LocalFuture<'_, io::Result<Vec<(OsString, OsString)>>> {
		Box::pin(async move {
			let PlanState::Ready(ready) = &self.planned.state else {
				return Ok(Vec::new());
			};
			let folder = self.run.check_folder(&ready.environment.link_list).await?;
			Ok(ready
				.environment
				.variable_list(&folder.place(&self.place.root)))
		})
	}
}

impl PrepareStep for CrateStep<'_> {
	fn name(&self) -> &'static str {
		NAME
	}

	fn performed(&self) -> LocalFuture<'_, PrepareEnd> {
		Box::pin(async move {
			let Ok(env_list) = self.variable_list().await else {
				return PrepareEnd::Left;
			};
			let caller_list = caller_list(self.run, &env_list);
			let lock_list = self.candidate_list();
			if self.place.is_snapshot() {
				lent(
					&self.run.opened.workspace.root,
					&self.place.root,
					&lock_list,
				);
			}
			let before = content_list(&self.place.root, &lock_list);
			let setting = CargoSetting::read(&self.check_folder_root, &env_list);
			let told_map = [(DOWNLOAD, "downloading crates".to_owned())];
			let word = CargoWord::of(self.run.opened);
			let target_list = [setting.target_list, word.target_list()].concat();
			let found = prepared_crate_set(
				&CrateRequest {
					caller_list: &caller_list,
					directory: &self.check_folder_root,
					env_list: &env_list,
					is_all_feature: word.names_feature(),
					is_locked: !self.is_repair && self.tracked_lock().is_some(),
					is_offline: self.run.opened.is_offline,
					target_list: &target_list,
				},
				&PrepareLane {
					run: self.run,
					told_map: &told_map,
				},
			)
			.await;
			let has_changed = before != content_list(&self.place.root, &lock_list);
			self.end(found, has_changed)
		})
	}

	fn place(&self) -> &Path {
		&self.check_folder_root
	}
}

pub(crate) fn caller_list(
	run: &CheckRun<'_>,
	env_list: &[(OsString, OsString)],
) -> Vec<(OsString, OsString)> {
	let mut variable_map = run.opened.workspace.caller.variable_map.clone();
	variable_map.extend(env_list.iter().cloned());
	variable_map.into_iter().collect()
}

fn content_list(root: &Path, lock_list: &[PathBuf]) -> Vec<Option<Vec<u8>>> {
	lock_list
		.iter()
		.map(|lock| fs::read(root.join(lock)).ok())
		.collect()
}

fn lent(from: &Path, to: &Path, lock_list: &[PathBuf]) {
	for lock in lock_list {
		let absent = to.join(lock);
		if !absent.exists() {
			let _: Option<u64> = fs::copy(from.join(lock), absent).ok();
		}
	}
}

pub(crate) fn prepared_variable_list(
	job: &CheckJob<'_>,
	place: &Workplace,
	env_list: &[(OsString, OsString)],
) -> Vec<(OsString, OsString)> {
	let Some(step) = CrateStep::of(job.run, job.planned, place) else {
		return Vec::new();
	};
	let is_ready = job
		.run
		.prepare
		.known(NAME, &step.check_folder_root)
		.is_some_and(|end| end.is_ready());
	let has_cache = CargoSetting::read(&step.check_folder_root, env_list).compiles_in_a_cache();
	is_ready
		.then(|| (OFFLINE.0.into(), OFFLINE.1.into()))
		.into_iter()
		.chain(has_cache.then(|| (WRAPPER.into(), OsStr::new("").to_owned())))
		.collect()
}

pub(crate) fn repaired_lock_set<'call>(
	run: &'call CheckRun<'call>,
	check_list: impl Iterator<Item = (&'call Arc<PlannedCheck>, &'call ReadyCheck)> + 'call,
) -> LocalFuture<'call, bool> {
	Box::pin(async move {
		let opened = run.opened;
		let place = Workplace::worktree(&opened.workspace, &Attempt::first(opened.listed));
		let mut has_changed = false;
		for (planned, _) in check_list {
			let step = CrateStep::of(run, planned, &place).map(|step| CrateStep {
				is_repair: true,
				..step
			});
			if let Some(repair) = step.filter(|repair| repair.tracked_lock().is_some()) {
				has_changed |= run.prepare.ended(&repair).await == PrepareEnd::Changed;
			}
		}
		has_changed
	})
}

pub(crate) fn unprepared<'call>(
	job: &'call CheckJob<'call>,
	place: &'call Workplace,
) -> LocalFuture<'call, Option<AttemptEnd>> {
	Box::pin(async move {
		let step = CrateStep::of(job.run, job.planned, place)?;
		let end = job.run.prepare.ended(&step).await;
		match &end {
			PrepareEnd::Changed if !job.attempt.is_renewed && !place.is_snapshot() => {
				Some(renewed_at_once(job, job.attempt.clone(), place.kind).await)
			}
			PrepareEnd::Stopped => Some(AttemptEnd::ended(CheckEnd::not_run("stopped"))),
			PrepareEnd::Changed
			| PrepareEnd::Failed(_, _)
			| PrepareEnd::Left
			| PrepareEnd::Ready
			| PrepareEnd::Refused(_) => job.run.prepare.refusal(&step, &end).map(AttemptEnd::ended),
		}
	})
}
