use std::fs;

use crate::git::Git;
use crate::tree_state::{TreeState, remove};
use crate::trouble::{Attempt, OnDisk as _};

pub(crate) fn visited(git: &Git<'_>, id: &str) -> Attempt<()> {
	let base = git.place.repository();
	let index = base.join(".git/index");
	let back = git.text(&["rev-parse", "HEAD"])?;
	let kept_index = fs::read(&index).at("read", &index)?;
	let kept = TreeState::read(git, &[])?;
	for commit in [id, &back] {
		git.run(&["reset", "--hard", "--quiet", commit])?;
		git.run(&["clean", "--force", "-d", "--quiet"])?;
	}
	let found = TreeState::read(git, &[])?;
	for path in found.file_map.keys() {
		if !kept.file_map.contains_key(path) {
			remove(&base.join(path))?;
		}
	}
	for (path, state) in &kept.file_map {
		let is_same = found
			.file_map
			.get(path)
			.is_some_and(|other| other.same_content(state));
		if !is_same {
			state.write(&base.join(path))?;
		}
	}
	fs::write(&index, kept_index).at("write", &index)
}
