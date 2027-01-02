use std::collections::BTreeSet;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use jiff::Timestamp;
use once::Key;
use trace::{
	Access, Annex, Place, RecordedInput, Refused, Trace, Unseen, UsedPath, changed_input,
	foreign_input, used_list,
};
use tree::EntryKind;
use verdict::VerdictStore;
use workspace::View;

use crate::parallel::core_count;
use crate::recorded_memory::{RecordedMemory, RecordedOutcome, with_place};
use crate::stored_record::{Known, StoredRecord};
use crate::traced_choice::traced_choice;
use crate::used_place::UsedPlace;
use crate::whole_tree::with_whole_tree;

#[derive(Clone, Copy, Debug)]
pub struct RecordedRun<'run> {
	pub copied_list: &'run [(PathBuf, PathBuf)],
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
	Moved(BTreeSet<PathBuf>),
	OwnChange(PathBuf),
	RememberedChoice(String),
}

impl RecordedRun<'_> {
	pub(crate) fn foreign_input(&self, used_place: &UsedPlace) -> io::Result<Option<PathBuf>> {
		with_place(self.view, &self.own_place(used_place), |place| {
			foreign_input(self.trace, place)
		})
	}

	fn is_judged_elsewhere(&self, path: &Path) -> bool {
		!self.view.is_disk && path.starts_with(self.view.place)
	}

	fn is_made_by_itself(&self, path: &Path) -> bool {
		path.ancestors().any(|made| {
			self.trace.written_set.contains(made) || self.trace.created_set.contains(made)
		})
	}

	pub(crate) fn keep(
		&self,
		identity: &Key,
		used_place: &UsedPlace,
		promised: bool,
	) -> io::Result<RecordEnd> {
		let own_place = self.own_place(used_place);
		match self.recorded(&own_place, promised) {
			Ok(recorded) => {
				let _: Option<()> = used_place.stamp_table().keep().ok();
				let record = StoredRecord {
					known: Known::Trace(recorded),
					made: self.now,
				};
				RecordedMemory::keep(self.store, &self.outcome.key(identity), record)
					.map(|()| RecordEnd::Kept)
			}
			Err(end) => Ok(end),
		}
	}

	fn moved_set(
		&self,
		trace: &Trace,
		place: &Place<'_>,
		used_place: &UsedPlace,
	) -> BTreeSet<PathBuf> {
		let started = SystemTime::try_from(self.started).unwrap_or(UNIX_EPOCH);
		let used_list: Vec<UsedPath> = used_list(trace, started, place)
			.into_iter()
			.filter(|used| {
				!self.is_judged_elsewhere(&used.path)
					&& (used.access != Access::Absent || !self.is_made_by_itself(&used.path))
			})
			.map(|used| self.told(used))
			.collect();
		used_place
			.stamp_table()
			.moved_list(&used_list, core_count())
			.into_iter()
			.map(|path| self.named(&path))
			.collect()
	}

	fn named(&self, path: &Path) -> PathBuf {
		path.strip_prefix(self.view.place)
			.unwrap_or(path)
			.to_path_buf()
	}

	fn own_place(&self, used_place: &UsedPlace) -> UsedPlace {
		used_place
			.at(self.view.place, self.run_folder_list)
			.with_copied(self.copied_list)
	}

	fn recorded(&self, used_place: &UsedPlace, promised: bool) -> Result<RecordedInput, RecordEnd> {
		if let Some(option) = traced_choice(self.trace) {
			return Err(RecordEnd::RememberedChoice(option));
		}
		if let Some(cause) = self.unknown_input(used_place, promised) {
			return Err(RecordEnd::LeftOut(cause));
		}
		if let Some(path) = used_place
			.annex()
			.and_then(|annex| self.unseen_above(annex))
		{
			return Err(RecordEnd::LeftOut(format!(
				"its copy of the files does not see {path}",
				path = path.display()
			)));
		}
		let annexed = used_place
			.annex()
			.map_or_else(|| self.trace.clone(), |annex| self.trace.annexed(annex));
		with_place(self.view, used_place, |place| {
			if let Some(path) = changed_input(self.trace, place) {
				return Err(RecordEnd::OwnChange(self.named(&path)));
			}
			let whole = self
				.counts_whole_tree
				.then(|| with_whole_tree(&annexed, self.view))
				.transpose()
				.map_err(RecordEnd::LeftOut)?;
			let recorded = RecordedInput::new(whole.as_ref().unwrap_or(&annexed), place)
				.map_err(|error| RecordEnd::LeftOut(error.to_string()));
			let moved_set = self.moved_set(&annexed, place, used_place);
			if moved_set.is_empty() {
				recorded.map(|known| {
					known.with_refused(self.trace.refused_set.iter().map(Refused::address))
				})
			} else {
				Err(RecordEnd::Moved(moved_set))
			}
		})
	}

	fn told(&self, used: UsedPath) -> UsedPath {
		let listing = self.view.listing;
		let Ok(path) = used.path.strip_prefix(self.view.place) else {
			return used;
		};
		let Some(stamp) = listing.stamp(path) else {
			return used;
		};
		let is_link = listing
			.tree
			.get(path)
			.is_some_and(|entry| entry.kind == EntryKind::Symlink);
		if is_link {
			UsedPath {
				first_own: used.first_own.or(Some(stamp)),
				..used
			}
		} else {
			UsedPath {
				first_seen: used.first_seen.or(Some(stamp)),
				..used
			}
		}
	}

	fn unknown_input(&self, used_place: &UsedPlace, promised: bool) -> Option<String> {
		let is_unknown = |unseen: &&Unseen| match unseen {
			Unseen::Repository(_) => false,
			Unseen::Daemon(_) | Unseen::Network(_) => !promised,
			Unseen::AsyncRing | Unseen::NotFollowed(_) => true,
		};
		self.trace
			.unseen_list
			.iter()
			.find(is_unknown)
			.map(ToString::to_string)
			.or_else(|| {
				self.trace
					.access_map
					.keys()
					.filter(|_| !promised)
					.find(|path| used_place.tool_state().is_fetch_memory_of_nix(path))
					.map(|path| {
						format!(
							"nix remembers in {path} what it fetched",
							path = path.display()
						)
					})
			})
	}

	fn unseen_above(&self, annex: &Annex) -> Option<PathBuf> {
		let is_there = |place: &Path| fs::symlink_metadata(place).is_ok();
		self.trace.access_map.keys().find_map(|path| {
			let origin = annex.above(path)?;
			(is_there(&origin) && !is_there(path)).then_some(origin)
		})
	}
}
