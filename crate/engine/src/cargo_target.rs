use std::collections::BTreeMap;
use std::ffi::OsString;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use capture::{Call, LocalFuture, Step, StepEnd, StepRunner as _, on_thread};
use lockfile::LockFile;
use rust::{StaleGuard, clean_call_list, seed_target};
use serde::Deserialize;
use tree::ObjectId;
use workspace::RepositoryFolder;

use crate::admission::target_lane;
use crate::cargo_folder::donor_list;
use crate::start_mark::start_time;
use crate::step_lane::StepLane;

#[derive(Clone, Copy)]
pub(crate) struct CargoTarget<'run> {
	pub env_list: &'run [(OsString, OsString)],
	pub folder: &'static str,
	pub input_map: &'run BTreeMap<PathBuf, ObjectId>,
	pub is_forced: bool,
	pub is_guarded: bool,
	pub repository: &'run RepositoryFolder,
	pub root: &'run Path,
	pub scratch: &'run Path,
	pub step: &'run StepLane<'run>,
	pub target_dir: &'run Path,
}

#[derive(Debug, Deserialize)]
struct Metadata {
	packages: Vec<MetadataPackage>,
}

#[derive(Debug, Deserialize)]
struct MetadataPackage {
	name: String,
}

impl CargoTarget<'_> {
	fn clean(&self) -> LocalFuture<'_, io::Result<()>> {
		Box::pin(async move {
			let member_list = self.member_list().await;
			let call_list = clean_call_list(self.root, self.target_dir, &member_list)?;
			let mut is_clean = !call_list.is_empty();
			for call in call_list {
				is_clean &= self.is_passed("clean", call).await;
			}
			if is_clean || self.step.is_stopped() {
				return Ok(());
			}
			let target = self.target_dir.to_path_buf();
			on_thread(move || removed(&target)).await?
		})
	}

	fn donor(&self) -> Option<(PathBuf, LockFile)> {
		donor_list(self.folder)
			.into_iter()
			.filter_map(|name| fs::read_to_string(memo_path(self.repository, name)).ok())
			.map(PathBuf::from)
			.filter(|path| path != self.target_dir && path.is_dir())
			.find_map(|path| {
				let lane = self.repository.lane(&target_lane(&path));
				let lock = LockFile::try_exclusive(&lane).ok().flatten()?;
				Some((path, lock))
			})
	}

	fn is_passed<'call>(&'call self, label: &'call str, call: Call) -> LocalFuture<'call, bool> {
		Box::pin(async move {
			let scoped = self
				.env_list
				.iter()
				.fold(call.env_clear(), |known, (name, value)| {
					known.env(name, value)
				});
			let end = self.step.run(Step::new(label, scoped)).await;
			matches!(end, StepEnd::Ran(captured) if captured.passed())
		})
	}

	fn keep_memo(&self) {
		let path = memo_path(self.repository, self.folder);
		let _: Option<()> = path
			.parent()
			.and_then(|folder| fs::create_dir_all(folder).ok())
			.and_then(|()| fs::write(&path, self.target_dir.display().to_string()).ok());
	}

	fn member_list(&self) -> LocalFuture<'_, Vec<String>> {
		Box::pin(async move {
			let call = Call::new("cargo", self.root).argument_list([
				"metadata",
				"--no-deps",
				"--format-version",
				"1",
			]);
			let scoped = self
				.env_list
				.iter()
				.fold(call.env_clear(), |known, (name, value)| {
					known.env(name, value)
				});
			match self.step.run(Step::new("member", scoped)).await {
				StepEnd::Ran(captured) if captured.passed() => serde_json::from_slice::<Metadata>(
					&captured.stdout,
				)
				.map_or_default(|metadata| {
					metadata
						.packages
						.into_iter()
						.map(|package| package.name)
						.collect()
				}),
				StepEnd::NotStarted(_)
				| StepEnd::Ran(_)
				| StepEnd::Stopped
				| StepEnd::TimedOut(_) => Vec::new(),
			}
		})
	}

	pub(crate) fn prepare(&self) -> LocalFuture<'_, io::Result<()>> {
		Box::pin(async move {
			self.seed().await;
			if self.is_guarded {
				let guard = StaleGuard::new(self.target_dir);
				if guard.is_stale(self.input_map, self.root)? || self.is_forced {
					self.clean().await?;
				}
				guard.keep(self.input_map, start_time(self.scratch)?)?;
			}
			self.keep_memo();
			Ok(())
		})
	}

	fn seed(&self) -> LocalFuture<'_, ()> {
		Box::pin(async move {
			if !is_empty(self.target_dir) {
				return;
			}
			let Some((donor, lock)) = self.donor() else {
				return;
			};
			let member_list = self.member_list().await;
			if member_list.is_empty() {
				return;
			}
			let target = self.target_dir.to_path_buf();
			let seeded = on_thread(move || {
				let seeded = seed_target(&donor, &target, &member_list).map(drop);
				drop(lock);
				seeded
			})
			.await;
			drop(seeded);
		})
	}
}

fn is_empty(folder: &Path) -> bool {
	fs::read_dir(folder).map_or(true, |mut entry_list| entry_list.next().is_none())
}

fn memo_path(repository: &RepositoryFolder, folder: &str) -> PathBuf {
	repository.root().join("target").join(folder)
}

fn removed(target: &Path) -> io::Result<()> {
	match fs::remove_dir_all(target) {
		Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
		_ => Ok(()),
	}
}
