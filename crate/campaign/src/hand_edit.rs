use std::fs;
use std::path::{Path, PathBuf};

use crate::byte_text::ByteText;
use crate::change::{Change, Manner, NewContent};
use crate::git::Git;
use crate::place::removed;
use crate::tree_state::FileState;
use crate::trouble::{Attempt, OnDisk as _, Trouble};

const TRIES_START: &str = "# ";

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct HandEdit {
	pub name: String,
	pub patch: String,
	pub tries: String,
}

impl HandEdit {
	pub(crate) fn change_list(&self, git: &Git<'_>) -> Attempt<Option<Vec<Change>>> {
		let base = git.place.repository();
		let scratch = git.place.root.join("scratch");
		removed(&scratch)?;
		fs::create_dir_all(&scratch).at("make", &scratch)?;
		let path_list = self.path_list();
		for path in &path_list {
			if let Some(state) = FileState::read(&base.join(path))? {
				state.write(&scratch.join(path))?;
			}
		}
		let call = git
			.place
			.git()
			.argument("-C")
			.argument(&scratch)
			.argument_list(["apply", "--whitespace=nowarn", "-"])
			.with_stdin(self.patch.clone())
			.env("GIT_CEILING_DIRECTORIES", &git.place.root);
		let is_applied = git.runner.run(&call)?.passed();
		let found = if is_applied {
			path_list
				.iter()
				.map(|path| changed(path, &base, &scratch))
				.collect::<Attempt<Vec<_>>>()
				.map(|change_list| Some(change_list.into_iter().flatten().collect::<Vec<_>>()))
		} else {
			Ok(None)
		}?;
		removed(&scratch)?;
		Ok(found.filter(|change_list| !change_list.is_empty()))
	}

	fn path_list(&self) -> Vec<PathBuf> {
		let mut found: Vec<PathBuf> = self
			.patch
			.lines()
			.filter_map(|line| {
				line.strip_prefix("--- a/")
					.or_else(|| line.strip_prefix("+++ b/"))
			})
			.map(PathBuf::from)
			.collect();
		found.sort_unstable();
		found.dedup();
		found
	}

	fn read(path: &Path) -> Attempt<Self> {
		let text = fs::read_to_string(path).at("read", path)?;
		let refused =
			|reason: &str| Trouble::Plan(format!("{path}: {reason}", path = path.display()));
		let (goal, diff) = text
			.split_once('\n')
			.and_then(|(line, rest)| line.strip_prefix(TRIES_START).zip(Some(rest)))
			.ok_or_else(|| refused("the first line has to say what it tries: `# ..`"))?;
		let edit = Self {
			name: path
				.file_stem()
				.unwrap_or_default()
				.to_string_lossy()
				.into_owned(),
			patch: diff.to_owned(),
			tries: goal.trim().to_owned(),
		};
		if edit.path_list().is_empty() {
			return Err(refused("no file is named with `--- a/` or `+++ b/`"));
		}
		Ok(edit)
	}
}

fn changed(path: &Path, base: &Path, scratch: &Path) -> Attempt<Option<Change>> {
	let before = FileState::read(&base.join(path))?;
	let after = FileState::read(&scratch.join(path))?;
	Ok(match (before, after) {
		(Some(_), None) => Some(Change::Remove(ByteText::of_path(path))),
		(known, Some(state)) if known.as_ref().is_none_or(|old| !old.same_content(&state)) => {
			Some(Change::Write(NewContent {
				is_executable: Some(state.is_executable()),
				content: ByteText(state.content),
				manner: Manner::InPlace,
				path: ByteText::of_path(path),
			}))
		}
		(None | Some(_), None | Some(_)) => None,
	})
}

pub(crate) fn hand_edit_list(folder: &Path) -> Attempt<Vec<HandEdit>> {
	if !folder.is_dir() {
		return Ok(Vec::new());
	}
	let mut path_list = Vec::new();
	for entry in fs::read_dir(folder).at("list", folder)? {
		path_list.push(entry.at("list", folder)?.path());
	}
	path_list.sort_unstable();
	path_list.iter().map(|path| HandEdit::read(path)).collect()
}
