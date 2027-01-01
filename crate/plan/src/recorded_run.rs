use std::fs::{self, Metadata};
use std::io;
use std::os::unix::fs::MetadataExt as _;
use std::path::{Path, PathBuf};
use std::time::Duration;

use jiff::Timestamp;
use once::Key;
use trace::{Access, RecordedInput, Trace, changed_input};
use verdict::VerdictStore;
use workspace::View;

use crate::recorded_memory::{RecordedMemory, RecordedOutcome, with_place};
use crate::unrecorded_path::UnrecordedPath;
use crate::whole_tree::with_whole_tree;

const CLOCK_STEP: Duration = Duration::from_millis(20);

#[derive(Clone, Copy, Debug)]
pub struct RecordedRun<'run> {
	pub counts_whole_tree: bool,
	pub now: Timestamp,
	pub outcome: RecordedOutcome,
	pub run_folder_list: &'run [PathBuf],
	pub started: Timestamp,
	pub store: &'run VerdictStore,
	pub trace: &'run Trace,
	pub view: &'run View<'run>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum RecordEnd {
	Kept,
	LeftOut(String),
}

impl RecordedRun<'_> {
	fn is_changed_since_start(&self, path: &Path, access: Access) -> bool {
		let used = self.view.place.join(path);
		fs::symlink_metadata(&used).is_ok_and(|metadata| {
			if metadata.is_dir() {
				self.is_other_folder(&metadata)
					|| (self.is_folder_changed(&metadata, access) && !self.is_written_into(&used))
			} else {
				self.is_since_start(changed_at(&metadata))
			}
		})
	}

	fn is_folder_changed(&self, metadata: &Metadata, access: Access) -> bool {
		let is_moved_in =
			(metadata.ctime(), metadata.ctime_nsec()) != (metadata.mtime(), metadata.mtime_nsec());
		self.is_since_start(changed_at(metadata)) && (access == Access::List || is_moved_in)
	}

	fn is_made_by_itself(&self, path: &Path) -> bool {
		let absolute = self.view.place.join(path);
		absolute.ancestors().any(|made| {
			self.trace.written_set.contains(made) || self.trace.created_set.contains(made)
		})
	}

	fn is_other_folder(&self, metadata: &Metadata) -> bool {
		let born = metadata
			.created()
			.ok()
			.and_then(|time| Timestamp::try_from(time).ok());
		self.is_since_start(born.or_else(|| changed_at(metadata)))
	}

	fn is_since_start(&self, time: Option<Timestamp>) -> bool {
		let limit = self
			.started
			.saturating_sub(CLOCK_STEP)
			.unwrap_or(self.started);
		time.is_some_and(|moment| moment >= limit)
	}

	fn is_written_into(&self, folder: &Path) -> bool {
		self.trace
			.written_set
			.iter()
			.any(|written| written.parent() == Some(folder))
	}

	pub(crate) fn keep(
		&self,
		identity: &Key,
		unrecorded: &UnrecordedPath,
	) -> io::Result<RecordEnd> {
		let place_unrecorded = unrecorded.at(self.view.place, self.run_folder_list);
		match self.recorded(&place_unrecorded) {
			Ok(recorded) => {
				let _: Option<()> = unrecorded.stamp_table().keep().ok();
				RecordedMemory::keep(self.store, &self.outcome.key(identity), &recorded, self.now)
					.map(|()| RecordEnd::Kept)
			}
			Err(cause) => Ok(RecordEnd::LeftOut(cause)),
		}
	}

	fn recorded(&self, unrecorded: &UnrecordedPath) -> Result<RecordedInput, String> {
		if let Some(unseen) = self.trace.unseen_list.first() {
			return Err(unseen.to_string());
		}
		if let Some(refused) = self.trace.refused_set.first() {
			return Err(refused.to_string());
		}
		let modified = with_place(self.view, unrecorded, |place| {
			changed_input(self.trace, place)
		});
		if let Some(path) = modified {
			return Err(format!(
				"the run changed its own input {path}",
				path = path.display()
			));
		}
		let whole = self
			.counts_whole_tree
			.then(|| with_whole_tree(self.trace, self.view))
			.transpose()?;
		let trace = whole.as_ref().unwrap_or(self.trace);
		let recorded = with_place(self.view, unrecorded, |place| {
			RecordedInput::new(trace, place)
		})
		.map_err(|error| error.to_string())?;
		let moved = recorded
			.path_list()
			.filter(|(path, access)| *access != Access::Absent || !self.is_made_by_itself(path))
			.find(|(path, access)| self.is_changed_since_start(path, *access))
			.map(|(path, _)| path);
		if let Some(path) = moved {
			return Err(format!(
				"{path} changed during the run",
				path = path.display()
			));
		}
		Ok(recorded)
	}
}

fn changed_at(metadata: &Metadata) -> Option<Timestamp> {
	let nanosecond = i32::try_from(metadata.ctime_nsec()).ok()?;
	Timestamp::new(metadata.ctime(), nanosecond).ok()
}
