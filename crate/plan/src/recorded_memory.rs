use std::collections::BTreeSet;
use std::io;
use std::path::{Path, PathBuf};
use std::time::Duration;

use jiff::Timestamp;
use once::{Key, KeyEncoder};
use setting::Check;
use trace::{Access, ChangedName, Place, ProjectRoot, probe, refuses};
use verdict::VerdictStore;
use workspace::{View, Workspace};

use crate::answer::Trust;
use crate::repository_state::RepositoryState;
use crate::stored_record::{Known, StoredRecord};
use crate::unread_store::UnreadStore;
use crate::used_place::UsedPlace;
use crate::way_out::way_out;
use crate::{OnlySeen, Reason};

const DOMAIN: &str = "check recorded input";
const FAILURE_DOMAIN: &str = "check recorded input of a failure";
const FORMAT_VERSION: u32 = 6;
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

#[derive(Clone, Debug)]
pub(crate) struct Validity {
	pub limit: Option<Duration>,
	pub now: Timestamp,
	pub promise: Option<String>,
}

#[derive(Debug, Default)]
pub(crate) struct RecordedMemory {
	failed_list: Vec<StoredRecord>,
	passed_list: Vec<StoredRecord>,
}

impl RecordedMemory {
	pub(crate) fn changed_name_list(
		&self,
		workspace: &Workspace,
		used_place: &UsedPlace,
	) -> Vec<ChangedName> {
		let Some(Known::Trace(recorded)) = self.newest().map(|record| &record.known) else {
			return Vec::new();
		};
		let own_place = used_place.at(&workspace.root, &[]);
		with_place(&workspace.view(), &own_place, |place| {
			recorded.changed_name_list(place).unwrap_or_default()
		})
	}

	fn holds_beyond_the_tree(&self, workspace: &Workspace, used_place: &UsedPlace) -> bool {
		let tree = &workspace.listing.tree;
		let base = workspace.base.as_ref().map(|found| &found.tree);
		let is_beyond = |path: &Path| {
			path.is_absolute()
				|| ![Some(tree), base]
					.into_iter()
					.flatten()
					.any(|known| known.contains(path) || known.has_folder(path))
		};
		let own_place = used_place.at(&workspace.root, &[]);
		with_place(&workspace.view(), &own_place, |place| {
			self.passed_list.iter().any(|record| match &record.known {
				Known::Promise(_) => false,
				Known::Trace(recorded) => {
					matches!(recorded.difference_of(place, &is_beyond), Ok(None))
				}
			})
		})
	}

	pub(crate) fn keep(store: &VerdictStore, key: &Key, record: StoredRecord) -> io::Result<()> {
		let now = record.made;
		store.store().push_record(key, &record.text()?, KEPT, now)
	}

	fn last_traced(&self) -> Option<Timestamp> {
		self.failed_list
			.iter()
			.chain(&self.passed_list)
			.filter(|record| matches!(record.known, Known::Trace(_)))
			.map(|record| record.made)
			.max()
	}

	fn newest(&self) -> Option<&StoredRecord> {
		self.failed_list
			.first()
			.into_iter()
			.chain(self.passed_list.first())
			.max_by_key(|record| record.made)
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

	pub(crate) const fn proves_no_pass(&self) -> bool {
		self.passed_list.is_empty()
	}

	pub(crate) fn read(store: &VerdictStore, identity: &Key) -> io::Result<Self> {
		let read = |outcome: RecordedOutcome| -> io::Result<Vec<StoredRecord>> {
			Ok(store
				.store()
				.record_list(&outcome.key(identity))?
				.iter()
				.filter_map(|byte_list| StoredRecord::read(byte_list))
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
		used_place: &UsedPlace,
		touched_set: &BTreeSet<PathBuf>,
	) -> bool {
		touched_set.iter().any(|path| {
			self.failed_list
				.iter()
				.chain(&self.passed_list)
				.any(|record| match &record.known {
					Known::Promise(_) => true,
					Known::Trace(recorded) => recorded.touches(path),
				})
		}) || !self.holds_beyond_the_tree(workspace, used_place)
	}

	fn trust(&self, view: &View<'_>, used_place: &UsedPlace, validity: &Validity) -> Trust {
		let last_traced = self.last_traced();
		with_place(view, used_place, |place| {
			let holds = |record_list: &[StoredRecord], limit: Option<Duration>| {
				record_list.iter().any(|record| {
					record.is_fresh(limit, validity.now)
						&& match &record.known {
							Known::Promise(promise) => {
								Some(&promise.text) == validity.promise.as_ref()
									&& last_traced.is_none_or(|traced| traced < record.made)
									&& (promise.was_traced || probe().is_err())
							}
							Known::Trace(recorded) => {
								matches!(recorded.difference(place), Ok(None))
							}
						}
				})
			};
			Trust {
				failure: holds(&self.failed_list, None),
				pass: holds(&self.passed_list, validity.limit),
			}
		})
	}

	pub(crate) fn trust_in(
		&self,
		workspace: &Workspace,
		used_place: &UsedPlace,
		validity: &Validity,
	) -> Trust {
		if self.failed_list.is_empty() && self.passed_list.is_empty() {
			return Trust::default();
		}
		let own_place = used_place.at(&workspace.root, &[]);
		if workspace.is_worktree() {
			return self.trust(&workspace.view(), &own_place, validity);
		}
		workspace
			.disk()
			.ok()
			.filter(|disk| disk.tree == workspace.listing.tree)
			.map_or_else(Trust::default, |disk| {
				self.trust(
					&workspace.view_of(&disk, &workspace.root),
					&own_place,
					validity,
				)
			})
	}

	pub(crate) fn with_way_out(
		&self,
		reason: Reason,
		check: &Check,
		used_place: &UsedPlace,
	) -> Reason {
		let Reason::OnlySeen(seen) = reason else {
			return reason;
		};
		let way_out = self.newest().and_then(|record| match &record.known {
			Known::Promise(_) => None,
			Known::Trace(recorded) => way_out(
				check,
				recorded
					.path_list()
					.filter(|&(path, access)| access == Access::Read && !used_place.names(path))
					.map(|(path, _)| path),
			),
		});
		Reason::OnlySeen(OnlySeen { way_out, ..seen })
	}
}

pub(crate) fn with_place<Output>(
	view: &View<'_>,
	used_place: &UsedPlace,
	act: impl FnOnce(&Place<'_>) -> Output,
) -> Output {
	let tree = &view.listing.tree;
	let root = ProjectRoot::new(view.place);
	let repository = RepositoryState::new(view, used_place.stamp_table());
	act(&Place {
		fixed: &|path: &Path| used_place.is_fixed(path),
		program: &|name| used_place.program_path().path(name),
		refuses: &|address| refuses(address),
		repository: &|path: &Path| repository.of(path),
		..Place::new(
			view.place,
			&|path, access| used_place.role(path, access, &root, tree),
			&|path, metadata| used_place.stamp_table().content(path, metadata),
		)
	})
}
