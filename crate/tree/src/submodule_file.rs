use std::io;
use std::path::Path;

use crate::submodule_source::SubmoduleSource;
use crate::{Content, Git, Tree};

pub(crate) fn submodule_file(
	git: &Git<'_>,
	tree: &Tree,
	path: &Path,
) -> io::Result<Option<Vec<u8>>> {
	let Some(module) = tree.submodule_around(path) else {
		return Ok(None);
	};
	let found = tree
		.get(module)
		.and_then(|entry| SubmoduleSource::new(git, tree).find(module, &entry.id));
	let (Some((own_git, own_tree)), Ok(inner)) = (found, path.strip_prefix(module)) else {
		return Ok(None);
	};
	match own_tree.get(inner) {
		None => submodule_file(&own_git, &own_tree, inner),
		Some(entry) if entry.kind.is_regular() => Content::new(Some(&own_git), None)
			.read(inner, entry)
			.map(Some),
		Some(_) => Ok(None),
	}
}
