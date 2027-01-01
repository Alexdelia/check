use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, Metadata};
use std::io::{self, ErrorKind};
use std::path::Path;

use crate::folder_content::{FolderContent, InnerPlace};
use crate::folder_memory::{FolderMemory, KnownFolder, StampDigest};
use crate::index_file::IndexFile;
use crate::record::path_of;
use crate::sight::Sight;
use crate::tracked_folder::{TrackedFolder, parent};
use crate::version_store::is_in_version_store;
use crate::{Stamp, parallel};

const CHUNK_SIZE: usize = 256;

#[derive(Clone, Copy, Debug)]
pub(crate) struct FolderSurvey<'survey> {
	pub index: &'survey IndexFile,
	pub root: &'survey Path,
	pub tracked: &'survey TrackedFolder<'survey>,
}

#[derive(Debug, Default)]
pub(crate) struct FolderChange {
	pub changed_list: Vec<(usize, SeenFolder)>,
	pub content_map: BTreeMap<Vec<u8>, BTreeSet<Vec<u8>>>,
	pub unknown_list: Vec<InnerPlace>,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct KnownName<'known> {
	pub ignored_set: &'known BTreeSet<Vec<u8>>,
	pub untracked_set: &'known BTreeSet<Vec<u8>>,
}

#[derive(Debug)]
pub(crate) struct SeenFolder {
	pub known: KnownFolder,
	pub sight: Option<Sight>,
}

impl FolderSurvey<'_> {
	fn accounts_for(&self, memory: &FolderMemory, place: &InnerPlace) -> bool {
		let path = place.path.as_slice();
		if place.is_folder {
			is_ignored_folder(&memory.ignored_set, path)
				|| memory.has_folder(path)
				|| self.index.is_submodule(path)
		} else {
			self.is_tracked_file(path)
				|| memory.ignored_set.contains(path)
				|| memory.file(path).is_some_and(|file| file.is_untracked)
		}
	}

	pub(crate) fn change(&self, memory: &FolderMemory) -> Option<FolderChange> {
		let covered = memory
			.folder_list
			.iter()
			.filter(|folder| self.tracked.contains(&folder.path))
			.count();
		if covered != self.tracked.count() {
			return None;
		}
		let chunk_list: Vec<&[KnownFolder]> = memory.folder_list.chunks(CHUNK_SIZE).collect();
		let same_list = parallel::map(&chunk_list, |chunk| {
			chunk
				.iter()
				.map(|folder| self.is_same(folder))
				.collect::<Vec<bool>>()
		});
		let mut change = FolderChange::default();
		for (position, folder) in memory
			.folder_list
			.iter()
			.enumerate()
			.zip(same_list.into_iter().flatten())
			.filter_map(|(located, is_same)| (!is_same).then_some(located))
		{
			let seen = self.reread(memory, folder, &mut change)?;
			change.changed_list.push((position, seen));
		}
		Some(change)
	}

	fn is_same(&self, folder: &KnownFolder) -> bool {
		let is_same_name =
			!folder.is_walked || folder.name_digest == self.tracked.name_digest(&folder.path);
		is_same_name
			&& standing(self.root, &folder.path)
				.is_ok_and(|found| stamp_of(found.as_ref()) == folder.stamp)
	}

	fn is_tracked_file(&self, path: &[u8]) -> bool {
		self.index
			.find(path)
			.is_some_and(|file| !file.is_submodule())
	}

	fn reread(
		&self,
		memory: &FolderMemory,
		folder: &KnownFolder,
		change: &mut FolderChange,
	) -> Option<SeenFolder> {
		if !folder.is_walked {
			let metadata = standing(self.root, &folder.path).ok()??;
			return Some(self.seen(&folder.path, false, Some(&metadata)));
		}
		let content = FolderContent::read(self.root, &folder.path)?;
		let present_set = content.inner_list.iter().map(InnerPlace::listed_name);
		change
			.content_map
			.extend([(folder.path.clone(), present_set.collect())]);
		change.unknown_list.extend(
			content
				.inner_list
				.into_iter()
				.filter(|place| !self.accounts_for(memory, place)),
		);
		Some(self.seen(&folder.path, true, Some(&content.metadata)))
	}

	fn seen(&self, path: &[u8], is_walked: bool, metadata: Option<&Metadata>) -> SeenFolder {
		SeenFolder {
			known: KnownFolder {
				is_walked,
				name_digest: self.tracked.name_digest(path),
				path: path.to_vec(),
				stamp: stamp_of(metadata),
			},
			sight: metadata.map(Sight::of),
		}
	}

	pub(crate) fn unreached(
		&self,
		reached_list: &[SeenFolder],
		ignored_set: &BTreeSet<Vec<u8>>,
	) -> Option<Vec<SeenFolder>> {
		let reached_set: BTreeSet<&[u8]> = reached_list
			.iter()
			.map(|folder| folder.known.path.as_slice())
			.collect();
		self.tracked
			.path_list()
			.into_iter()
			.filter(|path| !reached_set.contains(path))
			.map(|path| {
				let is_never_listed = is_below_ignored_folder(ignored_set, path)
					|| is_in_version_store(&path_of(path).join("file"));
				let found = standing(self.root, path).ok()?;
				(found.is_none() || is_never_listed)
					.then(|| self.seen(path, !is_never_listed, found.as_ref()))
			})
			.collect()
	}

	pub(crate) fn walked(
		&self,
		start: Vec<Vec<u8>>,
		known: KnownName<'_>,
	) -> Option<Vec<SeenFolder>> {
		let mut folder_list = Vec::new();
		let mut level = start;
		while !level.is_empty() {
			let found_list = parallel::map(&level, |path| self.walked_folder(path, known));
			level = Vec::new();
			for found in found_list {
				let (folder, inner_list) = found?;
				folder_list.push(folder);
				level.extend(inner_list);
			}
		}
		Some(folder_list)
	}

	fn walked_folder(
		&self,
		path: &[u8],
		known: KnownName<'_>,
	) -> Option<(SeenFolder, Vec<Vec<u8>>)> {
		let content = FolderContent::read(self.root, path)?;
		let mut inner_list = Vec::new();
		for place in content.inner_list {
			if place.is_folder {
				let is_left_out = is_ignored_folder(known.ignored_set, &place.path)
					|| self.index.is_submodule(&place.path);
				inner_list.extend((!is_left_out).then_some(place.path));
				continue;
			}
			let is_known = self.is_tracked_file(&place.path)
				|| known.untracked_set.contains(&place.path)
				|| known.ignored_set.contains(&place.path);
			if !is_known {
				return None;
			}
		}
		Some((self.seen(path, true, Some(&content.metadata)), inner_list))
	}
}

fn is_below_ignored_folder(ignored_set: &BTreeSet<Vec<u8>>, path: &[u8]) -> bool {
	let mut above = path;
	while !above.is_empty() {
		if is_ignored_folder(ignored_set, above) {
			return true;
		}
		above = parent(above);
	}
	false
}

pub(crate) fn is_ignored_folder(ignored_set: &BTreeSet<Vec<u8>>, path: &[u8]) -> bool {
	ignored_set.contains([path, b"/"].concat().as_slice())
}

fn stamp_of(metadata: Option<&Metadata>) -> StampDigest {
	metadata.map_or(StampDigest::NONE, |found| {
		StampDigest::of(&Stamp::of(found))
	})
}

fn standing(root: &Path, folder: &[u8]) -> io::Result<Option<Metadata>> {
	match fs::symlink_metadata(root.join(path_of(folder))) {
		Ok(metadata) if metadata.is_symlink() => Err(ErrorKind::NotADirectory.into()),
		Ok(metadata) => Ok(Some(metadata).filter(Metadata::is_dir)),
		Err(error) if matches!(error.kind(), ErrorKind::NotADirectory | ErrorKind::NotFound) => {
			Ok(None)
		}
		Err(error) => Err(error),
	}
}
