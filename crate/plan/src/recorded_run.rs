use std::fs;
use std::io;
use std::os::unix::fs::MetadataExt as _;
use std::path::{Path, PathBuf};
use std::time::Duration;

use jiff::Timestamp;
use once::Key;
use trace::{Access, RecordedInput, Trace};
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
	fn is_changed_since_start(&self, path: &Path) -> bool {
		let Ok(metadata) = fs::symlink_metadata(self.view.place.join(path)) else {
			return false;
		};
		let is_folder_of_a_written_file = metadata.is_dir()
			&& self
				.trace
				.written_set
				.iter()
				.any(|written| written.parent() == Some(&self.view.place.join(path)));
		let limit = self
			.started
			.saturating_sub(CLOCK_STEP)
			.unwrap_or(self.started);
		let changed = Timestamp::new(
			metadata.ctime(),
			i32::try_from(metadata.ctime_nsec()).unwrap_or_default(),
		);
		!is_folder_of_a_written_file && changed.is_ok_and(|time| time >= limit)
	}

	fn is_made_by_itself(&self, path: &Path) -> bool {
		let absolute = self.view.place.join(path);
		absolute.ancestors().any(|made| {
			self.trace.written_set.contains(made) || self.trace.created_set.contains(made)
		})
	}

	pub(crate) fn keep(
		&self,
		identity: &Key,
		unrecorded: &UnrecordedPath,
	) -> io::Result<RecordEnd> {
		let place_unrecorded = unrecorded.at(self.view.place, self.run_folder_list);
		match self.recorded(&place_unrecorded) {
			Ok(recorded) => {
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
		let modified = self
			.trace
			.modified_set
			.iter()
			.find(|path| !unrecorded.covers(path));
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
			.map(|(path, _)| path)
			.find(|path| self.is_changed_since_start(path));
		if let Some(path) = moved {
			return Err(format!(
				"{path} changed during the run",
				path = path.display()
			));
		}
		Ok(recorded)
	}
}
