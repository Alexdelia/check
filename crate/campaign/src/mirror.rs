use std::collections::BTreeSet;
use std::fs::File;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use crate::git::Git;
use crate::tree_state::{FileKind, FileState, TreeState, remove};
use crate::trouble::{Attempt, OnDisk as _};

const TIME_STEP: Duration = Duration::from_secs(1);

#[derive(Debug)]
pub(crate) struct Mirror {
	last_time: SystemTime,
}

impl Mirror {
	pub(crate) const fn new() -> Self {
		Self {
			last_time: SystemTime::UNIX_EPOCH,
		}
	}

	fn next_time(&mut self, git: &Git<'_>) -> SystemTime {
		let now = git.runner.now();
		let later = self
			.last_time
			.checked_add(TIME_STEP)
			.unwrap_or(self.last_time);
		self.last_time = now.max(later);
		self.last_time
	}

	pub(crate) fn sync(
		&mut self,
		git: &Git<'_>,
		wanted: &TreeState,
		ignored_list: &[PathBuf],
	) -> Attempt<()> {
		let time = self.next_time(git);
		let base = git.place.repository();
		let known = TreeState::read(git, ignored_list)?;
		for path in known.file_map.keys() {
			if !wanted.file_map.contains_key(path) {
				remove(&base.join(path))?;
			}
		}
		for (path, state) in &wanted.file_map {
			let is_same = known
				.file_map
				.get(path)
				.is_some_and(|found| found.same_content(state));
			if !is_same {
				written(&base.join(path), state, time)?;
			}
		}
		same_index(git, &known.tracked_set, &wanted.tracked_set)
	}
}

fn same_index(git: &Git<'_>, known: &BTreeSet<PathBuf>, wanted: &BTreeSet<PathBuf>) -> Attempt<()> {
	let gone: Vec<PathBuf> = known.difference(wanted).cloned().collect();
	let added: Vec<PathBuf> = wanted
		.difference(known)
		.filter(|path| git.place.repository().join(path).symlink_metadata().is_ok())
		.cloned()
		.collect();
	git.on_path_list(&["rm", "--cached", "--quiet", "--force", "-r"], &gone)?;
	git.on_path_list(&["add", "--force"], &added)
}

fn written(path: &Path, state: &FileState, time: SystemTime) -> Attempt<()> {
	state.write(path)?;
	if state.kind != FileKind::File {
		return Ok(());
	}
	File::open(path)
		.and_then(|file| file.set_modified(time))
		.at("set the time of", path)
}
