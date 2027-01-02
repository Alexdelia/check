use std::collections::BTreeSet;
use std::fs;
use std::hash::{DefaultHasher, Hash as _, Hasher as _};
use std::os::unix::ffi::OsStrExt as _;
use std::path::PathBuf;

use crate::folder_memory::{FolderMemory, KnownFile, StampDigest};
use crate::index_file::IndexedFile;
use crate::known_listing::ListingRound;
use crate::listed_file::ListedFile;
use crate::listing_draft::{ListingDraft, RULE_NAME};
use crate::record::path_of;
use crate::sight::Sight;
use crate::worktree::disk_file;
use crate::disk::kind_of;
use crate::{Entry, EntryKind, GitError, WorktreeListing, parallel};

#[derive(Default)]
struct Collected {
	file_list: Vec<ListedFile>,
	known_list: Vec<KnownFile>,
	untracked_set: BTreeSet<PathBuf>,
}

fn changed_file(
	draft: &ListingDraft,
	round: &ListingRound<'_>,
	path: &[u8],
) -> Result<Option<ListedFile>, GitError> {
	let name = path_of(path);
	let tracked = round.index.find(path).map(|file| file.entry);
	if let Some(known) = draft.memory.file(path).filter(|file| !file.is_from_index)
		&& let Ok(metadata) = fs::symlink_metadata(round.root.join(&name))
	{
		let sight = Sight::of(&metadata);
		if known.stamp == StampDigest::of(&sight.stamp) {
			let kind = kind_of(&metadata).map_or(known.entry.kind, |found| {
				round
					.git
					.kind_by_mode(found, tracked.map(|entry| entry.kind))
			});
			return Ok(Some(ListedFile {
				entry: Entry {
					kind,
					..known.entry
				},
				path: name,
				sight: Some(sight),
			}));
		}
	}
	disk_file(round.git, round.root, name, tracked.as_ref())
}

fn collected(draft: &ListingDraft, round: &ListingRound<'_>) -> Option<Collected> {
	let mut doubtful_set: BTreeSet<&[u8]> = draft.doubtful_set.iter().map(Vec::as_slice).collect();
	doubtful_set.extend(round.touched_iter());
	let mut collected = from_index(round, &doubtful_set);
	doubtful_set.extend(draft.untracked_set.iter().map(Vec::as_slice));
	let path_list: Vec<&[u8]> = doubtful_set.into_iter().collect();
	let found_list = parallel::map(&path_list, |path| changed_file(draft, round, path));
	for (path, found) in path_list.iter().zip(found_list) {
		if let Some(file) = found.ok()? {
			let is_untracked = draft.untracked_set.contains(*path);
			if is_untracked {
				let _: bool = collected.untracked_set.insert(file.path.clone());
			}
			if file.entry.kind != EntryKind::Submodule {
				let known = known_file(round, &file, is_untracked);
				collected.known_list.push(known);
			}
			collected.file_list.push(file);
		}
	}
	collected
		.known_list
		.sort_unstable_by(|left, right| left.path.cmp(&right.path));
	Some(collected)
}

pub(crate) fn finished(
	draft: ListingDraft,
	round: &ListingRound<'_>,
) -> Option<(WorktreeListing, Option<FolderMemory>)> {
	let Collected {
		file_list,
		known_list,
		untracked_set,
	} = collected(&draft, round)?;
	let rule = rule_digest(round);
	if draft.is_remembered && rule != draft.memory.rule {
		return None;
	}
	let learned = learned(draft, round, known_list, rule, &file_list);
	let listing = WorktreeListing::of(file_list, untracked_set, round.begun, &round.device_map);
	Some((listing, learned))
}

fn from_index(round: &ListingRound<'_>, doubtful_set: &BTreeSet<&[u8]>) -> Collected {
	let is_sure = |file: &IndexedFile| !doubtful_set.contains(round.index.path(file));
	Collected {
		file_list: round
			.index
			.file_list()
			.iter()
			.zip(&round.seen_list)
			.filter(|(file, _)| is_sure(file))
			.map(|(file, seen)| listed(round, file, seen.sight))
			.collect(),
		known_list: round
			.decided_list
			.iter()
			.filter(|file| !doubtful_set.contains(file.path.as_slice()))
			.cloned()
			.collect(),
		untracked_set: BTreeSet::new(),
	}
}

fn is_rule(file: &ListedFile) -> bool {
	file.path.as_os_str().as_bytes().ends_with(RULE_NAME)
}

fn is_rule_settled(
	draft: &ListingDraft,
	round: &ListingRound<'_>,
	file_list: &[ListedFile],
) -> bool {
	let ignored_rule_iter = draft
		.memory
		.ignored_set
		.iter()
		.filter(|path| path.ends_with(RULE_NAME))
		.map(|path| path_of(path));
	file_list
		.iter()
		.filter(|file| is_rule(file))
		.map(|file| file.path.clone())
		.chain(ignored_rule_iter)
		.all(|path| {
			fs::symlink_metadata(round.root.join(path)).is_ok_and(|metadata| {
				!metadata.is_symlink() && Sight::of(&metadata).stamp.is_old_at(round.begun)
			})
		})
}

fn known_file(round: &ListingRound<'_>, file: &ListedFile, is_untracked: bool) -> KnownFile {
	let stamp = file
		.sight
		.filter(|seen| seen.stamp.is_old_at(round.begun) && round.is_local(&file.path, seen.device))
		.map(|seen| seen.stamp);
	KnownFile {
		entry: file.entry,
		is_from_index: false,
		is_untracked,
		path: file.path.as_os_str().as_bytes().to_vec(),
		stamp: stamp.as_ref().map_or(StampDigest::NONE, StampDigest::of),
	}
}

fn learned(
	draft: ListingDraft,
	round: &ListingRound<'_>,
	known_list: Vec<KnownFile>,
	rule: u64,
	file_list: &[ListedFile],
) -> Option<FolderMemory> {
	let has_news = draft.has_news || known_list != draft.memory.file_list;
	if !(has_news && draft.can_be_kept) {
		return None;
	}
	let is_same_source = draft.memory.has_same_source();
	(is_same_source && is_rule_settled(&draft, round, file_list)).then_some(FolderMemory {
		file_list: known_list,
		rule,
		..draft.memory
	})
}

fn listed(round: &ListingRound<'_>, file: &IndexedFile, sight: Option<Sight>) -> ListedFile {
	ListedFile {
		entry: file.entry,
		path: path_of(round.index.path(file)),
		sight,
	}
}

fn rule_digest(round: &ListingRound<'_>) -> u64 {
	let mut hasher = DefaultHasher::new();
	for file in round.index.file_list() {
		let path = round.index.path(file);
		if file.is_submodule() {
			(path, "submodule").hash(&mut hasher);
		}
		if !file.is_submodule() && path.ends_with(RULE_NAME) {
			let only_known_by_index = (!file.is_trusted).then_some(file.entry.id);
			(path, only_known_by_index).hash(&mut hasher);
		}
	}
	hasher.finish()
}
