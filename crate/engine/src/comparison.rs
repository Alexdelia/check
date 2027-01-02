use std::collections::BTreeSet;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use jiff::Timestamp;
use plan::{PlanState, PlannedCheck, ReadyCheck};
use setting::{Kind, UnitRule};
use tree::{Entry, EntryKind, GitError, Snapshot, Tree, WorktreeListing};
use verdict::{Subject, VerdictStore};
use workspace::{Target, Workspace};

use crate::change_time::is_changed_since;
use crate::folder_watch::Stir;
use crate::input_stamp::InputStamp;
use crate::judged_listing::JudgedListing;
use crate::movement::Movement;
use crate::workplace::PlaceKind;
use crate::writer_memory::WriterMemory;

pub(crate) struct Comparison {
	pub after: Arc<WorktreeListing>,
	pub before: JudgedListing,
	pub kind: PlaceKind,
	pub known_folder_set: BTreeSet<PathBuf>,
	pub now: Timestamp,
	pub planned: Arc<PlannedCheck>,
	pub root: PathBuf,
	pub snapshot: Option<Arc<Snapshot>>,
	pub stamp: Arc<InputStamp>,
	pub started: Option<Timestamp>,
	pub stir: Stir,
	pub store: Option<VerdictStore>,
	pub was_alone: bool,
	pub workspace: Arc<Workspace>,
	pub written_set: BTreeSet<PathBuf>,
}

impl Comparison {
	fn changed_set(&self, different_set: &BTreeSet<PathBuf>) -> BTreeSet<PathBuf> {
		let before = self.before.get();
		let (Some(started), Some(_)) = (self.started, &self.workspace.git) else {
			return BTreeSet::new();
		};
		different_set
			.iter()
			.filter(|path| {
				before
					.tree
					.get(path)
					.is_some_and(|entry| entry.kind != EntryKind::Submodule)
			})
			.filter(|path| !before.untracked_set.contains(*path))
			.filter(|path| !self.planned.leaves_out(path))
			.filter(|path| self.stamp.is_written_since(&self.root, path, started))
			.cloned()
			.collect()
	}

	fn is_file_unit(&self) -> bool {
		self.planned.check.unit == UnitRule::File
	}

	fn is_free_to_write_the_message(&self) -> bool {
		matches!(self.workspace.target, Target::Message(_))
			&& !matches!(self.planned.check.kind, Kind::Policy(_))
	}

	fn is_made_by_the_run(&self, path: &Path) -> bool {
		self.kind == PlaceKind::Snapshot
			&& self.was_alone
			&& !self.before.get().tree.contains(path)
			&& self
				.started
				.is_some_and(|started| is_changed_since(&self.root.join(path), started))
	}

	fn listing(&self) -> Result<Arc<WorktreeListing>, GitError> {
		let before = &self.before.get().tree;
		let unmoved_set = self.unmoved_set(before)?;
		let made_set: BTreeSet<&Path> = self
			.after
			.tree
			.iter()
			.map(|(path, _)| path)
			.filter(|path| self.is_made_by_the_run(path))
			.collect();
		if unmoved_set.is_empty() && made_set.is_empty() {
			return Ok(Arc::clone(&self.after));
		}
		let kept_entry = |path: &Path, entry: &Entry| {
			let known = before.get(path).filter(|_| unmoved_set.contains(path));
			(path.to_path_buf(), *known.unwrap_or(entry))
		};
		Ok(Arc::new(WorktreeListing::new(
			Tree::from_entry_list(
				self.after
					.tree
					.iter()
					.filter(|(path, _)| !made_set.contains(path))
					.map(|(path, entry)| kept_entry(path, entry))
					.collect(),
			),
			self.after
				.untracked_set
				.iter()
				.filter(|path| !made_set.contains(path.as_path()))
				.cloned()
				.collect(),
		)))
	}

	fn memory(&self, ready: &ReadyCheck) -> WriterMemory {
		self.store
			.as_ref()
			.and_then(|store| WriterMemory::read(store, &ready.identity, self.now).ok())
			.unwrap_or_default()
	}

	fn moved_set(
		&self,
		ready: &ReadyCheck,
		different_set: &BTreeSet<PathBuf>,
	) -> BTreeSet<PathBuf> {
		if let Target::Message(path) = &self.workspace.target {
			return BTreeSet::from([path.clone()]);
		}
		let named = |is_named: &dyn Fn(&PathBuf) -> bool| -> BTreeSet<PathBuf> {
			different_set
				.iter()
				.filter(|path| is_named(path))
				.cloned()
				.collect()
		};
		let input_set = named(&|path| ready.input_set.contains(path));
		let appeared_set = named(&|path| !self.before.get().tree.contains(path));
		let ignored_set = ready
			.ignored_list
			.iter()
			.filter(|path| self.written_set.contains(*path))
			.cloned()
			.collect();
		let set_list = [input_set, appeared_set, ignored_set];
		if self.planned.check.recorded {
			return set_list.into_iter().flatten().collect();
		}
		set_list
			.into_iter()
			.find(|path_set| !path_set.is_empty())
			.unwrap_or_default()
	}

	fn moved_unit_set(
		&self,
		ready: &ReadyCheck,
		listing: &WorktreeListing,
	) -> io::Result<BTreeSet<Subject>> {
		if self.is_free_to_write_the_message() {
			return Ok(BTreeSet::new());
		}
		let key_list = self
			.planned
			.key_list(&self.workspace.view_of(listing, &self.root))?;
		let key_of = |position: usize| key_list.get(position).copied().flatten();
		Ok(ready
			.run_list
			.iter()
			.enumerate()
			.filter(|(position, unit)| key_of(*position) != Some(unit.key))
			.map(|(_, unit)| unit.subject.clone())
			.collect())
	}

	pub(crate) fn movement(self) -> io::Result<Movement> {
		let PlanState::Ready(ready) = &self.planned.state else {
			return Ok(Movement::default());
		};
		let listing = self.listing().map_err(io::Error::other)?;
		let different_set = listing.tree.difference(&self.before.get().tree);
		let moved_unit_set = self.moved_unit_set(ready, &listing)?;
		let moved_set = if moved_unit_set.is_empty() {
			BTreeSet::new()
		} else {
			self.moved_set(ready, &different_set)
		};
		let is_untouched = self.written_set.is_empty() && self.stir.folder_set.is_empty();
		let memory = if is_untouched {
			WriterMemory::default()
		} else {
			self.memory(ready)
		};
		let touched_set = self.touched_set(ready, &different_set, &memory);
		let unexplained_folder_set = self.unexplained_folder_set(&memory);
		let touched_unit_set = if unexplained_folder_set.is_empty() {
			self.unit_set_of(ready, &touched_set)
		} else {
			ready
				.run_list
				.iter()
				.map(|unit| unit.subject.clone())
				.collect()
		};
		Ok(Movement {
			changed_set: self.changed_set(&different_set),
			listing,
			memory,
			moved_set,
			moved_unit_set,
			stirred_set: self.stir.folder_set,
			touched_set,
			touched_unit_set,
			unexplained_folder_set,
			written_set: self.written_set,
		})
	}

	fn touched_set(
		&self,
		ready: &ReadyCheck,
		different_set: &BTreeSet<PathBuf>,
		memory: &WriterMemory,
	) -> BTreeSet<PathBuf> {
		let own_change_set = self.planned.own_change_set();
		self.written_set
			.iter()
			.filter(|path| ready.input_set.contains(*path) || ready.shared_set.contains(*path))
			.filter(|path| !different_set.contains(*path))
			.filter(|path| !own_change_set.contains(*path))
			.filter(|path| !memory.replaced_set.contains(*path))
			.cloned()
			.collect()
	}

	fn unexplained_folder_set(&self, memory: &WriterMemory) -> BTreeSet<PathBuf> {
		if self.kind == PlaceKind::Snapshot {
			return BTreeSet::new();
		}
		self.stir
			.folder_set
			.iter()
			.filter(|folder| !self.known_folder_set.contains(*folder))
			.filter(|folder| self.stir.is_git_moved || !memory.folder_set.contains(*folder))
			.cloned()
			.collect()
	}

	fn unit_set_of(&self, ready: &ReadyCheck, path_set: &BTreeSet<PathBuf>) -> BTreeSet<Subject> {
		let reads_each = path_set
			.iter()
			.any(|path| !self.is_file_unit() || ready.shared_set.contains(path));
		ready
			.run_list
			.iter()
			.map(|unit| &unit.subject)
			.filter(|subject| {
				reads_each || subject.path().is_some_and(|path| path_set.contains(path))
			})
			.cloned()
			.collect()
	}

	fn unmoved_set(&self, before: &Tree) -> Result<BTreeSet<PathBuf>, GitError> {
		let Some(git) = &self.workspace.git else {
			return Ok(BTreeSet::new());
		};
		let path_list: Vec<PathBuf> = self
			.after
			.tree
			.difference(before)
			.into_iter()
			.filter(|path| self.after.tree.contains(path) && before.contains(path))
			.collect();
		if path_list.is_empty() {
			return Ok(BTreeSet::new());
		}
		self.snapshot.as_ref().map_or_else(
			|| git.unmoved_set(before, &path_list),
			|snapshot| snapshot.unmoved_set(git, &path_list),
		)
	}
}
