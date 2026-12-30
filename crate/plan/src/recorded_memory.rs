use std::collections::BTreeSet;
use std::io;
use std::path::{Path, PathBuf};

use jiff::Timestamp;
use once::{Key, KeyEncoder};
use setting::Check;
use trace::{Place, RecordedInput};
use tree::EntryKind;
use verdict::VerdictStore;
use workspace::{View, Workspace};

use crate::answer::Trust;
use crate::entry_text::entry_text;
use crate::unread_store::UnreadStore;
use crate::unrecorded_path::UnrecordedPath;

const DOMAIN: &str = "check recorded input";
const FAILURE_DOMAIN: &str = "check recorded input of a failure";
const FORMAT_VERSION: u32 = 2;
const KEPT: usize = 8;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RecordedOutcome {
	Failed,
	Passed,
}

impl RecordedOutcome {
	pub(crate) fn key(self, identity: &Key) -> Key {
		let domain = match self {
			Self::Failed => FAILURE_DOMAIN,
			Self::Passed => DOMAIN,
		};
		let mut encoder = KeyEncoder::new(domain, FORMAT_VERSION);
		encoder.push_key(identity);
		encoder.key()
	}
}

#[derive(Debug, Default)]
pub(crate) struct RecordedMemory {
	failed_list: Vec<RecordedInput>,
	passed_list: Vec<RecordedInput>,
}

impl RecordedMemory {
	fn holds_beyond_the_tree(&self, workspace: &Workspace, unrecorded: &UnrecordedPath) -> bool {
		let tree = &workspace.listing.tree;
		let base = workspace.base.as_ref().map(|found| &found.tree);
		let is_beyond = |path: &Path| {
			path.is_absolute()
				|| ![Some(tree), base]
					.into_iter()
					.flatten()
					.any(|known| known.contains(path) || known.has_folder(path))
		};
		let place_unrecorded = unrecorded.at(&workspace.root, &[]);
		with_place(&workspace.view(), &place_unrecorded, |place| {
			self.passed_list
				.iter()
				.any(|recorded| matches!(recorded.difference_of(place, &is_beyond), Ok(None)))
		})
	}

	pub(crate) fn keep(
		store: &VerdictStore,
		key: &Key,
		recorded: &RecordedInput,
		now: Timestamp,
	) -> io::Result<()> {
		store
			.store()
			.push_record(key, &serde_json::to_vec(recorded)?, KEPT, now)
	}

	pub(crate) fn of(
		check: &Check,
		identity: &Key,
		store: Option<&VerdictStore>,
	) -> io::Result<Option<Self>> {
		if !check.recorded {
			return Ok(None);
		}
		store
			.map_or_else(
				|| Ok(Self::default()),
				|known| {
					Self::read(known, identity).map_err(|error| UnreadStore::error(known, error))
				},
			)
			.map(Some)
	}

	pub(crate) fn read(store: &VerdictStore, identity: &Key) -> io::Result<Self> {
		let read = |outcome: RecordedOutcome| -> io::Result<Vec<RecordedInput>> {
			Ok(store
				.store()
				.record_list(&outcome.key(identity))?
				.iter()
				.filter_map(|byte_list| serde_json::from_slice(byte_list).ok())
				.collect())
		};
		Ok(Self {
			failed_list: read(RecordedOutcome::Failed)?,
			passed_list: read(RecordedOutcome::Passed)?,
		})
	}

	pub(crate) fn touches(
		&self,
		workspace: &Workspace,
		unrecorded: &UnrecordedPath,
		touched_set: &BTreeSet<PathBuf>,
	) -> bool {
		self.passed_list.is_empty()
			|| touched_set.iter().any(|path| {
				self.failed_list
					.iter()
					.chain(&self.passed_list)
					.any(|recorded| recorded.touches(path))
			})
			|| !self.holds_beyond_the_tree(workspace, unrecorded)
	}

	fn trust(&self, view: &View<'_>, unrecorded: &UnrecordedPath) -> Trust {
		with_place(view, unrecorded, |place| {
			let holds = |recorded_list: &[RecordedInput]| {
				recorded_list
					.iter()
					.rev()
					.any(|recorded| matches!(recorded.difference(place), Ok(None)))
			};
			Trust {
				failure: holds(&self.failed_list),
				pass: holds(&self.passed_list),
			}
		})
	}

	pub(crate) fn trust_in(&self, workspace: &Workspace, unrecorded: &UnrecordedPath) -> Trust {
		if self.failed_list.is_empty() && self.passed_list.is_empty() {
			return Trust::default();
		}
		let place_unrecorded = unrecorded.at(&workspace.root, &[]);
		if workspace.is_worktree() {
			return self.trust(&workspace.view(), &place_unrecorded);
		}
		workspace
			.disk()
			.ok()
			.filter(|disk| disk.tree == workspace.listing.tree)
			.map_or_else(Trust::default, |disk| {
				self.trust(
					&workspace.view_of(&disk, &workspace.root),
					&place_unrecorded,
				)
			})
	}
}

pub(crate) fn with_place<Output>(
	view: &View<'_>,
	unrecorded: &UnrecordedPath,
	act: impl FnOnce(&Place<'_>) -> Output,
) -> Output {
	let tree = &view.listing.tree;
	act(&Place {
		fixed: &|path: &Path| unrecorded.is_fixed(path),
		ignored: &|path: &Path| unrecorded.covers(path),
		root: view.place,
		tracked: &|path: &Path| {
			tree.get(path)
				.filter(|entry| matches!(entry.kind, EntryKind::Executable | EntryKind::File))
				.map(entry_text)
		},
	})
}
