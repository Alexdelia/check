use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsString;
use std::fs;
use std::io::ErrorKind;
use std::os::unix::ffi::OsStringExt as _;
use std::path::{Path, PathBuf};

use crate::git::Git;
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
const SHOWN_COUNT: usize = 8;

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct Surroundings {
	pub fact_map: BTreeMap<&'static str, Vec<u8>>,
	pub home_set: BTreeSet<PathBuf>,
	pub hook_map: BTreeMap<PathBuf, FileState>,
	pub reference_map: BTreeMap<PathBuf, FileState>,
	pub tree: TreeState,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct Allowance {
	pub is_commit: bool,
	pub moved_list: Vec<PathBuf>,
	pub staged: Option<TreeState>,
}

impl Allowance {
	fn allows(&self, path: &Path, before: Option<&FileState>, after: Option<&FileState>) -> bool {
		if self.moved_list.iter().any(|moved| moved == path) {
			return true;
		}
		let staged = self
			.staged
			.as_ref()
			.and_then(|tree| tree.file_map.get(path));
		before
			.zip(after)
			.zip(staged)
			.is_some_and(|((known, found), wanted)| {
				!known.same_content(found) && found.same_content(wanted)
			})
	}

	fn allows_fact(&self, name: &str) -> bool {
		(self.is_commit && matches!(name, "index" | "status"))
			|| (!self.moved_list.is_empty() && name == "status")
	}
}

impl Surroundings {
	pub(crate) fn damage_list(&self, after: &Self, allowance: &Allowance) -> Vec<String> {
		let mut found = Vec::new();
		for (path, before) in &self.tree.file_map {
			let state = after.tree.file_map.get(path);
			let is_same = state == Some(before);
			if !is_same && !allowance.allows(path, Some(before), state) {
				found.push(format!(
					"{path}: {what}",
					path = path.display(),
					what = difference(before, state)
				));
			}
		}
		found.extend(
			after
				.tree
				.file_map
				.keys()
				.filter(|path| {
					!self.tree.file_map.contains_key(*path) && !allowance.allows(path, None, None)
				})
				.map(|path| format!("{path}: new file", path = path.display())),
		);
		found.extend(
			self.fact_map
				.iter()
				.filter(|(name, before)| {
					after.fact_map.get(*name) != Some(before) && !allowance.allows_fact(name)
				})
				.map(|(name, _)| format!("git: {name} changed")),
		);
		if self.hook_map != after.hook_map {
			found.push("git: hooks changed".to_owned());
		}
		if !same_content(&self.reference_map, &after.reference_map) {
			found.push("git: references changed".to_owned());
		}
		found.extend(
			self.home_set
				.symmetric_difference(&after.home_set)
				.map(|path| {
					let word = if self.home_set.contains(path) {
						"gone"
					} else {
						"new"
					};
					format!("home: {path} is {word}", path = path.display())
				}),
		);
		found
	}

	pub(crate) fn read(git: &Git<'_>, plan: &Plan) -> Attempt<Self> {
		let ignored_list: Vec<PathBuf> = plan
			.ignored
			.iter()
			.map(|input| input.path.clone())
			.collect();
		let folder = git.place.repository().join(".git");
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
		let mut fact_map = BTreeMap::from([("index", index), ("status", status)]);
		for name in GIT_FILE_LIST {
			let path = folder.join(name);
			let shown = if name == "logs/refs/stash" {
				"stash"
			} else {
				name
			};
			let content = FileState::read(&path)?.map(|state| state.content);
			drop(fact_map.insert(shown, content.unwrap_or_default()));
		}
		let state_list: Vec<PathBuf> = HOME_STATE_LIST
			.iter()
			.map(PathBuf::from)
			.chain(plan.home_state.iter().cloned())
			.collect();
		Ok(Self {
			fact_map,
			home_set: file_list(&git.place.home(), &state_list)?
				.into_iter()
				.collect(),
			hook_map: folder_map(&folder.join("hooks"))?,
			reference_map: folder_map(&folder.join("refs"))?,
			tree,
		})
	}

	pub(crate) fn repair(&self, after: &Self, base: &Path, allowance: &Allowance) -> Attempt<()> {
		for (path, before) in &self.tree.file_map {
			let state = after.tree.file_map.get(path);
			let is_same = state.is_some_and(|found| found.same_content(before));
			if !is_same && !allowance.allows(path, Some(before), state) {
				before.write(&base.join(path))?;
			}
		}
		after
			.tree
			.file_map
			.keys()
			.filter(|path| {
				!self.tree.file_map.contains_key(*path) && !allowance.allows(path, None, None)
			})
			.try_for_each(|path| remove(&base.join(path)))
	}
}

fn difference(before: &FileState, after: Option<&FileState>) -> String {
	let Some(state) = after else {
		return "gone".to_owned();
	};
	[
		(before.content != state.content, "content"),
		(before.kind != state.kind, "kind"),
		(before.mode != state.mode, "mode"),
		(before.time != state.time, "time"),
		(before.inode != state.inode, "inode"),
	]
	.into_iter()
	.filter_map(|(is_other, name)| is_other.then_some(name))
	.collect::<Vec<_>>()
	.join(", ")
}

fn file_list(base: &Path, skipped_list: &[PathBuf]) -> Attempt<Vec<PathBuf>> {
	let mut found = Vec::new();
	let mut folder_list = vec![PathBuf::new()];
	while let Some(folder) = folder_list.pop() {
		let full = base.join(&folder);
		let entry_list = match fs::read_dir(&full) {
			Ok(entry_list) => entry_list,
			Err(error) if error.kind() == ErrorKind::NotFound => continue,
			Err(error) => return Err(error).at("list", &full),
		};
		for entry in entry_list {
			let known = entry.at("list", &full)?;
			let path = folder.join(known.file_name());
			if skipped_list.contains(&path) {
				continue;
			}
			if known.file_type().at("read", &full)?.is_dir() {
				folder_list.push(path);
			} else {
				found.push(path);
			}
		}
	}
	found.sort_unstable();
	Ok(found)
}

pub(crate) fn shown(damage_list: &[String]) -> String {
	let rest = damage_list.len().saturating_sub(SHOWN_COUNT);
	let named = damage_list
		.iter()
		.take(SHOWN_COUNT)
		.map(String::as_str)
		.collect::<Vec<_>>()
		.join("; ");
	if rest == 0 {
		named
	} else {
		format!("{named}; {rest} more")
	}
}

fn after_byte(entry: &[u8], byte: u8) -> Option<&[u8]> {
	let at = entry.iter().position(|known| *known == byte)?;
	entry.get(at.checked_add(1)?..)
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

fn same_content(
	before: &BTreeMap<PathBuf, FileState>,
	after: &BTreeMap<PathBuf, FileState>,
) -> bool {
	before.len() == after.len()
		&& before.iter().all(|(path, state)| {
			after
				.get(path)
				.is_some_and(|found| found.same_content(state))
		})
}
