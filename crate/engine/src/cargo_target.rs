use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use capture::{LocalFuture, on_thread};
use lockfile::LockFile;
use rust::seed_target;
use trace::RecordedInput;
use workspace::RepositoryFolder;

use crate::admission::target_lane;
use crate::cargo_folder::cargo_folder;
use crate::cargo_unit::CargoUnit;
use crate::check_job::CheckJob;
use crate::execution::Execution;
use crate::start_mark::start_time;
use crate::target_use::TargetUse;

pub(crate) struct CargoTarget<'run> {
	execution: &'run Execution<'run>,
	folder: &'static str,
	job: &'run CheckJob<'run>,
	target_dir: &'run Path,
}

impl<'run> CargoTarget<'run> {
	fn donor(&self) -> Option<(PathBuf, LockFile)> {
		let repository = &self.job.run.opened.workspace.repository;
		let donor = fs::read_to_string(memo_path(repository, self.folder)).ok()?;
		let path = Some(PathBuf::from(donor)).filter(|path| {
			path != self.target_dir
				&& path.is_dir()
				&& path.file_name() == self.target_dir.file_name()
		})?;
		let lane = repository.lane(&target_lane(&path));
		let lock = LockFile::try_exclusive(&lane).ok().flatten()?;
		Some((path, lock))
	}

	fn keep_memo(&self) {
		let path = memo_path(&self.job.run.opened.workspace.repository, self.folder);
		let _: Option<()> = path
			.parent()
			.and_then(|folder| fs::create_dir_all(folder).ok())
			.and_then(|()| fs::write(&path, self.target_dir.display().to_string()).ok());
	}

	pub(crate) fn of(job: &'run CheckJob<'run>, execution: &'run Execution<'run>) -> Option<Self> {
		Some(Self {
			execution,
			folder: cargo_folder(&job.planned.check)?,
			job,
			target_dir: execution.prepared.target_dir.as_deref()?,
		})
	}

	pub(crate) fn prepare(&self) -> LocalFuture<'run, io::Result<Option<CargoUnit>>> {
		let target = Self { ..*self };
		Box::pin(async move {
			let job = target.job;
			let is_new = is_empty(target.target_dir);
			TargetUse {
				check: &job.planned.check.name,
				repository: &job.run.opened.workspace.repository,
				target_dir: target.target_dir,
			}
			.begun(start_time(&target.execution.prepared.folder.scratch)?)?;
			let found = CargoUnit::of(job, target.execution, target.target_dir.to_path_buf()).await;
			if let Some(unit) = &found {
				if is_new {
					target.seed(unit).await;
				}
				unit.settled(job.run.opened.is_forced).await?;
			}
			target.keep_memo();
			Ok(found)
		})
	}

	pub(crate) fn recorded(
		&self,
		unit: Option<CargoUnit>,
	) -> LocalFuture<'run, io::Result<Option<RecordedInput>>> {
		let execution = self.execution;
		Box::pin(async move {
			let Some(known) = unit else {
				return Ok(None);
			};
			let part_list = execution.step.part_list.take();
			known.recorded(part_list).await
		})
	}

	fn seed<'call>(&'call self, unit: &'call CargoUnit) -> LocalFuture<'call, ()> {
		Box::pin(async move {
			let name_list = unit.name_list();
			let Some((donor, lock)) = self.donor().filter(|_| !name_list.is_empty()) else {
				return;
			};
			let target = self.target_dir.to_path_buf();
			let seeded = on_thread(move || {
				let seeded = seed_target(&donor, &target, &name_list).map(drop);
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
