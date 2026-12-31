use std::fs;
use std::path::Path;
use std::time::SystemTime;

use capture::both;

use crate::folder_memory::{FolderMemory, StampDigest};
use crate::folder_survey::{FolderSurvey, SeenFolder};
use crate::git_listing::index_stamp;
use crate::ignore_source::{IgnoreSource, content_digest};
use crate::index_file::{IndexFile, IndexedFile, Touch};
use crate::listing_draft::ListingDraft;
use crate::listing_end::finished;
use crate::local_file_system::{DeviceMap, IsLocal};
use crate::record::path_of;
use crate::sight::Sight;
use crate::tracked_folder::TrackedFolder;
use crate::worktree::{Observer, listed_tree};
use crate::{Git, GitError, ListingMemory, WorktreeListing, parallel};

const ATTEMPT_LIMIT: usize = 10;
const CHUNK_SIZE: usize = 256;

#[derive(Clone, Copy, Debug)]
pub(crate) struct SeenFile {
	pub sight: Option<Sight>,
	pub touch: Touch,
}

pub(crate) struct ListingRound<'round> {
	pub begun: SystemTime,
	pub device_map: DeviceMap,
	pub git: &'round Git<'round>,
	pub index: &'round IndexFile,
	pub is_local: IsLocal<'round>,
	pub root: &'round Path,
	pub seen_list: Vec<SeenFile>,
	pub source: IgnoreSource<'round>,
	pub tracked: TrackedFolder<'round>,
}

impl ListingRound<'_> {
	fn has_decided(&self, memory: &FolderMemory) -> bool {
		self.touched_iter(Touch::Undecided).all(|(file, sight)| {
			let stamp = sight.map(|seen| StampDigest::of(&seen.stamp));
			memory.file(self.index.path(file)).is_some_and(|known| {
				known.is_from_index && known.entry == file.entry && Some(known.stamp) == stamp
			})
		})
	}

	pub(crate) fn is_settled(&self, folder_list: &[SeenFolder]) -> bool {
		folder_list.iter().all(|folder| {
			folder.sight.is_none_or(|seen| {
				seen.stamp.is_old_at(self.begun)
					&& (self.device_map.is_local(seen.device)
						|| (self.is_local)(&self.root.join(path_of(&folder.known.path))))
			})
		})
	}

	fn known(&self, stored: Option<FolderMemory>) -> Option<ListingDraft> {
		let memory = stored?;
		let is_same_source = memory.place == self.source.place_digest()
			&& memory
				.source_list
				.iter()
				.all(|(place, content)| content_digest(place) == *content);
		if is_same_source && self.has_decided(&memory) {
			ListingDraft::remembered(self, memory)
		} else {
			None
		}
	}

	fn listing(
		&self,
		stored: Option<FolderMemory>,
	) -> Option<(WorktreeListing, Option<FolderMemory>)> {
		self.known(stored)
			.and_then(|draft| finished(draft, self))
			.or_else(|| finished(ListingDraft::asked(self)?, self))
	}

	pub(crate) const fn survey(&self) -> FolderSurvey<'_> {
		FolderSurvey {
			index: self.index,
			root: self.root,
			tracked: &self.tracked,
		}
	}

	pub(crate) fn touched_iter(
		&self,
		wanted: Touch,
	) -> impl Iterator<Item = (&IndexedFile, Option<Sight>)> {
		self.index
			.file_list()
			.iter()
			.zip(&self.seen_list)
			.filter(move |(_, seen)| seen.touch == wanted)
			.map(|(file, seen)| (file, seen.sight))
	}
}

pub(crate) fn known_listing(
	git: &Git<'_>,
	memory: &ListingMemory<'_>,
	is_local: IsLocal<'_>,
) -> Result<WorktreeListing, GitError> {
	if let Some(listing) = own_listing(git, memory, is_local) {
		return Ok(listing);
	}
	let begun = (memory.now)();
	listed_tree(git, None, Some(Observer { begun, is_local }))
}

fn own_listing(
	git: &Git<'_>,
	memory: &ListingMemory<'_>,
	is_local: IsLocal<'_>,
) -> Option<WorktreeListing> {
	let root = git.root()?;
	let place = git.git_dir().join("index");
	for _ in 0..ATTEMPT_LIMIT {
		let stamp = index_stamp(&place)?;
		let index = IndexFile::read(&place, git.format()).ok()??;
		let begun = (memory.now)();
		let (seen_list, (tracked, stored)) = both(
			|| seen_list(root, &index),
			|| (TrackedFolder::of(&index), FolderMemory::read(&memory.file)),
		);
		let device_map = device_map(root, &index, &seen_list, is_local);
		if !device_map.is_all_local() {
			return None;
		}
		let round = ListingRound {
			begun,
			device_map,
			git,
			index: &index,
			is_local,
			root,
			seen_list,
			source: IgnoreSource {
				git,
				root,
				variable: memory.variable,
			},
			tracked,
		};
		let (listing, learned) = round.listing(stored)?;
		if index_stamp(&place) == Some(stamp) {
			let _: Option<()> = learned.and_then(|kept| kept.keep(&memory.file).ok());
			return Some(listing);
		}
	}
	None
}

fn device_map(
	root: &Path,
	index: &IndexFile,
	seen_list: &[SeenFile],
	is_local: IsLocal<'_>,
) -> DeviceMap {
	let mut device_map = DeviceMap::default();
	let own_device = fs::symlink_metadata(root)
		.ok()
		.map(|metadata| Sight::of(&metadata).device);
	device_map.learn_1(root, own_device, is_local);
	let mut last = own_device;
	for (file, seen) in index.file_list().iter().zip(seen_list) {
		let device = seen.sight.map(|sight| sight.device);
		if device != last {
			last = device;
			device_map.learn_1(&root.join(path_of(index.path(file))), device, is_local);
		}
	}
	device_map
}

fn seen_file(root: &Path, index: &IndexFile, file: &IndexedFile) -> SeenFile {
	let found = fs::symlink_metadata(root.join(path_of(index.path(file)))).ok();
	SeenFile {
		sight: found.as_ref().map(Sight::of),
		touch: file.touch(found.as_ref()),
	}
}

fn seen_list(root: &Path, index: &IndexFile) -> Vec<SeenFile> {
	let chunk_list: Vec<&[IndexedFile]> = index.file_list().chunks(CHUNK_SIZE).collect();
	parallel::map(&chunk_list, |chunk| {
		chunk
			.iter()
			.map(|file| seen_file(root, index, file))
			.collect::<Vec<SeenFile>>()
	})
	.into_iter()
	.flatten()
	.collect()
}
