use std::collections::{BTreeMap, BTreeSet};
use std::mem;
use std::path::PathBuf;
use std::slice;

use crate::folder_content::InnerPlace;
use crate::folder_memory::FolderMemory;
use crate::folder_survey::{FolderSurvey, KnownName, SeenFolder, is_ignored_folder};
use crate::git_answer::GitAnswer;
use crate::ignore_source::content_digest;
use crate::known_listing::ListingRound;
use crate::record::path_of;
use crate::tracked_folder::parent;

pub(crate) const RULE_NAME: &[u8] = b".gitignore";
const GONE_LIMIT: usize = 100;
const UNKNOWN_LIMIT: usize = 200;

#[derive(Debug)]
pub(crate) struct ListingDraft {
	pub can_be_kept: bool,
	pub doubtful_set: BTreeSet<Vec<u8>>,
	pub has_news: bool,
	pub is_remembered: bool,
	pub memory: FolderMemory,
	pub untracked_set: BTreeSet<Vec<u8>>,
}

#[derive(Default)]
struct Added {
	folder_list: Vec<SeenFolder>,
	untracked_set: BTreeSet<Vec<u8>>,
}

impl ListingDraft {
	pub(crate) fn asked(round: &ListingRound<'_>) -> Option<Self> {
		let place_set = round.source.place_set();
		let mut source_list: Vec<_> = place_set
			.iter()
			.flatten()
			.map(|place| (place.clone(), content_digest(place)))
			.collect();
		let answer = GitAnswer::whole(round.git).ok()?;
		source_list.extend(rule_place_list(round, &answer));
		let folder_list = place_set
			.filter(|_| !answer.has_nested)
			.and_then(|_| whole_walk(&round.survey(), &answer));
		let can_be_kept = folder_list
			.as_ref()
			.is_some_and(|found| round.is_settled(found));
		let mut memory = FolderMemory {
			ignored_set: answer.ignored_set,
			source_list,
			..FolderMemory::default()
		};
		take(&mut memory, folder_list.unwrap_or_default());
		Some(Self {
			can_be_kept,
			doubtful_set: answer.doubtful_set,
			has_news: true,
			is_remembered: false,
			memory,
			untracked_set: answer.untracked_set,
		})
	}

	pub(crate) fn remembered(round: &ListingRound<'_>, mut memory: FolderMemory) -> Option<Self> {
		let survey = round.survey();
		let change = survey.change(&memory)?;
		let mut has_news = !change.unknown_list.is_empty();
		let added = added(round, &mut memory, change.unknown_list)?;
		let mut can_be_kept = round.is_settled(&added.folder_list);
		forget_gone(&mut memory.ignored_set, &change.content_map);
		for (position, folder) in change.changed_list {
			can_be_kept &= round.is_settled(slice::from_ref(&folder));
			if let Some(slot) = memory.folder_list.get_mut(position) {
				has_news |= *slot != folder.known;
				*slot = folder.known;
			}
		}
		take(&mut memory, added.folder_list);
		let mut untracked_set = added.untracked_set;
		untracked_set.extend(
			memory
				.file_list
				.iter()
				.filter(|file| file.is_untracked && round.index.find(&file.path).is_none())
				.map(|file| file.path.clone()),
		);
		Some(Self {
			can_be_kept,
			doubtful_set: BTreeSet::new(),
			has_news,
			is_remembered: true,
			memory,
			untracked_set,
		})
	}
}

fn added(
	round: &ListingRound<'_>,
	memory: &mut FolderMemory,
	unknown_list: Vec<InnerPlace>,
) -> Option<Added> {
	if unknown_list.is_empty() {
		return Some(Added::default());
	}
	let path_list: Vec<&str> = unknown_list
		.iter()
		.map(|place| str::from_utf8(&place.path).ok())
		.collect::<Option<_>>()?;
	let is_rule_new = path_list
		.iter()
		.any(|path| path.as_bytes().ends_with(RULE_NAME));
	if is_rule_new || path_list.len() > UNKNOWN_LIMIT {
		return None;
	}
	let mut answer = GitAnswer::about(round.git, &path_list).ok()?;
	let has_rule = answer
		.ignored_set
		.iter()
		.chain(&answer.untracked_set)
		.any(|path| path.ends_with(RULE_NAME));
	if answer.has_nested || has_rule {
		return None;
	}
	memory.ignored_set.append(&mut answer.ignored_set);
	let is_answered = |place: &InnerPlace| {
		place.is_folder
			|| answer.untracked_set.contains(&place.path)
			|| memory.ignored_set.contains(&place.path)
	};
	if !unknown_list.iter().all(is_answered) {
		return None;
	}
	let start = unknown_list
		.into_iter()
		.filter(|place| place.is_folder && !is_ignored_folder(&memory.ignored_set, &place.path))
		.map(|place| place.path)
		.collect();
	let known = KnownName {
		ignored_set: &memory.ignored_set,
		untracked_set: &answer.untracked_set,
	};
	let folder_list = round.survey().walked(start, known)?;
	Some(Added {
		folder_list,
		untracked_set: mem::take(&mut answer.untracked_set),
	})
}

fn forget_gone(
	ignored_set: &mut BTreeSet<Vec<u8>>,
	content_map: &BTreeMap<Vec<u8>, BTreeSet<Vec<u8>>>,
) {
	let is_gone = |path: &[u8]| {
		let name = path.strip_suffix(b"/").unwrap_or(path);
		content_map
			.get(parent(name))
			.is_some_and(|present_set| !present_set.contains(path))
	};
	if !content_map.is_empty()
		&& ignored_set.iter().filter(|path| is_gone(path)).count() > GONE_LIMIT
	{
		ignored_set.retain(|path| !is_gone(path));
	}
}

fn rule_place_list(round: &ListingRound<'_>, answer: &GitAnswer) -> Vec<(PathBuf, u64)> {
	let tracked_iter = round
		.index
		.file_list()
		.iter()
		.map(|file| round.index.path(file));
	answer
		.ignored_set
		.iter()
		.chain(&answer.untracked_set)
		.map(Vec::as_slice)
		.chain(tracked_iter)
		.filter(|path| path.ends_with(RULE_NAME))
		.map(|path| round.root.join(path_of(path)))
		.map(|place| {
			let content = content_digest(&place);
			(place, content)
		})
		.collect()
}

fn whole_walk(survey: &FolderSurvey<'_>, answer: &GitAnswer) -> Option<Vec<SeenFolder>> {
	let known = KnownName {
		ignored_set: &answer.ignored_set,
		untracked_set: &answer.untracked_set,
	};
	let mut folder_list = survey.walked(vec![Vec::new()], known)?;
	let unreached_list = survey.unreached(&folder_list, &answer.ignored_set)?;
	folder_list.extend(unreached_list);
	Some(folder_list)
}

fn take(memory: &mut FolderMemory, seen_list: Vec<SeenFolder>) {
	memory
		.folder_list
		.extend(seen_list.into_iter().map(|seen| seen.known));
	memory
		.folder_list
		.sort_unstable_by(|left, right| left.path.cmp(&right.path));
}
