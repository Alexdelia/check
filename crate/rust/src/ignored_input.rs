use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use tree::{EntryKind, Tree};

use crate::unit_folder::is_immutable;

const PATH_LIMIT: usize = 5;

pub(crate) fn ignored_input_list(
	compiled_set: &BTreeSet<PathBuf>,
	tree: &Tree,
	root: &Path,
) -> Vec<PathBuf> {
	compiled_set
		.iter()
		.filter(|path| path.is_file() && !is_known(path, tree, root))
		.map(|path| path.strip_prefix(root).unwrap_or(path).to_path_buf())
		.collect::<BTreeSet<_>>()
		.into_iter()
		.take(PATH_LIMIT)
		.collect()
}

fn is_known(path: &Path, tree: &Tree, root: &Path) -> bool {
	is_immutable(path)
		|| is_listed(path, tree, root)
		|| fs::canonicalize(path)
			.is_ok_and(|real| is_immutable(&real) || is_listed(&real, tree, root))
}

fn is_listed(path: &Path, tree: &Tree, root: &Path) -> bool {
	path.strip_prefix(root).is_ok_and(|inside| {
		tree.get(inside)
			.is_some_and(|entry| entry.kind.is_regular())
			|| inside.ancestors().skip(1).any(|folder| {
				tree.get(folder)
					.is_some_and(|entry| entry.kind == EntryKind::Submodule)
			})
	})
}
