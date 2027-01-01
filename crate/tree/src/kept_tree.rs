use std::path::Path;

use crate::folder_memory::{entry, push_entry};
use crate::kept_file::{KeptReader, KeptWriter};
use crate::record::path_of;
use crate::resolved_tree::resolved;
use crate::stored_tree::commit_tree;
use crate::{Git, GitError, ObjectId, ResolvedTree, Tree};

const FORMAT: &str = concat!("check tree 1 ", env!("CARGO_PKG_VERSION"));
const NEWEST_COUNT: usize = 16;

fn keep(tree: &Tree, place: &Path) {
	let mut writer = KeptWriter::new(FORMAT);
	writer.push_count(tree.len());
	for (path, found) in tree.iter() {
		writer.push_bytes(path.as_os_str().as_encoded_bytes());
		push_entry(&mut writer, found);
	}
	let _: Option<()> = writer.keep_among(place, NEWEST_COUNT).ok();
}

fn kept(place: &Path) -> Option<Tree> {
	KeptReader::open(place, FORMAT)?
		.list(|item| Some((path_of(item.bytes()?), entry(item)?)))
		.map(Tree::from_entry_list)
}

pub(crate) fn resolved_tree(
	git: &Git<'_>,
	commit: &ObjectId,
	folder: &Path,
) -> Result<ResolvedTree, GitError> {
	let place = folder.join(commit.to_string());
	if let Some(tree) = kept(&place) {
		return Ok(resolved(git, tree));
	}
	let tree = commit_tree(git, commit)?;
	keep(&tree, &place);
	Ok(resolved(git, tree))
}
