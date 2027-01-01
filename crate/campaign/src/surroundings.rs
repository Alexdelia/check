use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsString;
use std::fs;
use std::os::unix::ffi::OsStringExt as _;
use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::change::Change;
use crate::file_list::file_list;
use crate::folder_mode::FolderMode;
use crate::git::Git;
use crate::git_lock::lock_set;
use crate::plan::Plan;
use crate::tree_state::{FileState, TreeState, remove};
use crate::trouble::{Attempt, OnDisk as _};

const GIT_FILE_LIST: [&str; 5] = [
	"HEAD",
	"config",
	"info/exclude",
	"logs/refs/stash",
	"packed-refs",
];
const HOME_STATE_LIST: [&str; 2] = [".cache", ".local/state"];
const INDEX: &str = "index";
const LOCK_GRACE: Duration = Duration::from_secs(1);

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(crate) struct Surroundings {
	pub edited_set: BTreeSet<PathBuf>,
	pub fact_map: BTreeMap<&'static str, Vec<u8>>,
	pub folder_mode: FolderMode,
	pub home_set: BTreeSet<PathBuf>,
	pub hook_map: BTreeMap<PathBuf, FileState>,
	pub index_file: Vec<u8>,
	pub lock_set: BTreeSet<PathBuf>,
	pub reference_map: BTreeMap<PathBuf, FileState>,
	pub tree: TreeState,
}

impl Surroundings {
	pub(crate) fn after_edit(mut self, change_list: &[Change]) -> Self {
		for change in change_list {
			change.apply_to(&mut self.tree.file_map);
			self.edited_set.extend(change.path_list());
		}
		self
	}

	pub(crate) fn has_same_reference(&self, after: &Self) -> bool {
		self.reference_map.len() == after.reference_map.len()
			&& self.reference_map.iter().all(|(path, state)| {
				after
					.reference_map
					.get(path)
					.is_some_and(|found| found.same_content(state))
			})
	}

	pub(crate) fn new_lock_list<'after>(
		&'after self,
		after: &'after Self,
	) -> impl Iterator<Item = &'after PathBuf> {
		after.lock_set.difference(&self.lock_set)
	}

	pub(crate) fn read(git: &Git<'_>, plan: &Plan) -> Attempt<Self> {
		let ignored_list: Vec<PathBuf> = plan
			.ignored
			.iter()
			.map(|input| input.path.clone())
			.collect();
		let base = git.place.repository();
		let folder = base.join(".git");
		let index = git.byte_list(&["ls-files", "-z", "--stage", "-v"])?;
		let status = git.byte_list(&[
			"status",
			"--porcelain=v2",
			"-z",
			"--no-renames",
			"--untracked-files=all",
		])?;
		let tree = TreeState::of(
			git,
			named_list(&index, |entry| after_byte(entry, b'\t')),
			named_list(&status, |entry| entry.strip_prefix(b"? ")),
			&ignored_list,
		)?;
		let mut fact_map = BTreeMap::from([(INDEX, index), ("status", status)]);
		for name in GIT_FILE_LIST {
			let shown = if name == "logs/refs/stash" {
				"stash"
			} else {
				name
			};
			drop(fact_map.insert(shown, content(&folder.join(name))?));
		}
		let state_list: Vec<PathBuf> = HOME_STATE_LIST
			.iter()
			.map(PathBuf::from)
			.chain(plan.home_state.iter().cloned())
			.collect();
		Ok(Self {
			edited_set: BTreeSet::new(),
			fact_map,
			folder_mode: FolderMode::read(&base, &tree)?,
			home_set: file_list(&git.place.home(), &state_list)?
				.into_iter()
				.collect(),
			hook_map: folder_map(&folder.join("hooks"))?,
			index_file: content(&folder.join(INDEX))?,
			lock_set: lock_set(&base)?,
			reference_map: folder_map(&folder.join("refs"))?,
			tree,
		})
	}

	pub(crate) fn read_after(&self, git: &Git<'_>, plan: &Plan) -> Attempt<Self> {
		let after = Self::read(git, plan)?;
		if self.new_lock_list(&after).next().is_none() {
			return Ok(after);
		}
		git.runner.pause(LOCK_GRACE)?;
		Self::read(git, plan)
	}

	pub(crate) fn repair(&self, after: &Self, base: &Path) -> Attempt<()> {
		self.folder_mode.restored(&after.folder_mode, base)?;
		self.new_lock_list(after)
			.try_for_each(|path| remove(&base.join(path)))?;
		for (path, before) in &self.tree.file_map {
			let is_time_known = !self.edited_set.contains(path);
			before.restored(
				after.tree.file_map.get(path),
				is_time_known,
				&base.join(path),
			)?;
		}
		after
			.tree
			.file_map
			.keys()
			.filter(|path| !self.tree.file_map.contains_key(*path))
			.try_for_each(|path| remove(&base.join(path)))?;
		if self.fact_map.get(INDEX) == after.fact_map.get(INDEX) {
			return Ok(());
		}
		let path = base.join(".git").join(INDEX);
		fs::write(&path, &self.index_file).at("write", &path)
	}
}

fn after_byte(entry: &[u8], byte: u8) -> Option<&[u8]> {
	let at = entry.iter().position(|known| *known == byte)?;
	entry.get(at.checked_add(1)?..)
}

fn content(path: &Path) -> Attempt<Vec<u8>> {
	Ok(FileState::read(path)?.map_or_default(|state| state.content))
}

fn folder_map(folder: &Path) -> Attempt<BTreeMap<PathBuf, FileState>> {
	file_list(folder, &[])?
		.into_iter()
		.filter_map(|path| {
			FileState::read(&folder.join(&path))
				.map(|found| found.map(|state| (path, state)))
				.transpose()
		})
		.collect()
}

fn named_list<F>(listing: &[u8], name: F) -> Vec<PathBuf>
where
	F: Fn(&[u8]) -> Option<&[u8]>,
{
	listing
		.split(|byte| *byte == 0)
		.filter_map(name)
		.map(|found| PathBuf::from(OsString::from_vec(found.to_vec())))
		.collect()
}
