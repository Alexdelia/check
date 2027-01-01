use std::collections::BTreeMap;
use std::path::PathBuf;

use crate::stored_tree::commit_tree;
use crate::submodule_source::{SubmoduleSource, submodule_list};
use crate::{Entry, EntryKind, Git, GitError, ObjectId, Tree, parallel};

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct ResolvedTree {
	pub absent_list: Vec<PathBuf>,
	pub tree: Tree,
}

pub(crate) fn absent_id(recorded: &ObjectId) -> ObjectId {
	let text = format!("submodule {recorded} without its files");
	ObjectId::of_blob(recorded.format(), text.as_bytes())
}

pub(crate) fn resolved(git: &Git<'_>, tree: Tree) -> ResolvedTree {
	let submodule_list = submodule_list(&tree);
	if submodule_list.is_empty() {
		return ResolvedTree {
			absent_list: Vec::new(),
			tree,
		};
	}
	let source = SubmoduleSource::new(git, &tree);
	let found_list = parallel::map(&submodule_list, |(path, commit)| {
		source
			.find(path, commit)
			.map(|(own_git, own_tree)| resolved(&own_git, own_tree))
	});
	let mut absent_list = Vec::new();
	let mut id_map = BTreeMap::new();
	for ((path, commit), found) in submodule_list.into_iter().zip(found_list) {
		match found {
			None => {
				let _: Option<ObjectId> = id_map.insert(path.clone(), absent_id(&commit));
				absent_list.push(path);
			}
			Some(own) if !own.absent_list.is_empty() => {
				absent_list.extend(own.absent_list.iter().map(|inner| path.join(inner)));
				let _: Option<ObjectId> = id_map.insert(path, own.tree.content_id(git.format()));
			}
			Some(_) => {}
		}
	}
	ResolvedTree {
		absent_list,
		tree: with_id(&tree, &id_map),
	}
}

pub(crate) fn resolved_tree(git: &Git<'_>, commit: &ObjectId) -> Result<ResolvedTree, GitError> {
	commit_tree(git, commit).map(|tree| resolved(git, tree))
}

fn with_id(tree: &Tree, id_map: &BTreeMap<PathBuf, ObjectId>) -> Tree {
	Tree::from_entry_list(
		tree.iter()
			.map(|(path, entry)| {
				let filled = id_map.get(path).map_or(*entry, |id| Entry {
					id: *id,
					kind: EntryKind::Submodule,
				});
				(path.to_path_buf(), filled)
			})
			.collect(),
	)
}
