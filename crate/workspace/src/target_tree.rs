use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use capture::both;
use tree::{DraftLedger, Git, GitError, ObjectId, ResolvedTree, Tree, WorktreeListing};

use crate::disk_listing::disk_listing;
use crate::judged_tree::JudgedTree;
use crate::repository_error::without_repository;
use crate::{ListingSource, OpenError, ProjectPlace, Target};

#[derive(Debug)]
pub(crate) struct TargetTree {
	pub absent_list: Vec<PathBuf>,
	pub branch: Option<String>,
	pub head: Option<ObjectId>,
	pub listing: WorktreeListing,
	pub judged: Option<JudgedTree>,
}

struct Listed {
	absent_list: Vec<PathBuf>,
	listing: WorktreeListing,
	tree_id: Option<ObjectId>,
}

impl TargetTree {
	fn of_commit(git: &Git<'static>, revision: &str) -> Result<Self, OpenError> {
		let commit = known_commit(git, revision)?;
		let (resolved, tree_id) = both(|| git.resolved_tree(&commit), || git.tree_id(&commit));
		let ResolvedTree { absent_list, tree } = resolved?;
		Ok(Self {
			absent_list,
			branch: None,
			head: Some(commit),
			listing: tracked(tree),
			judged: Some(JudgedTree {
				commit: Some(commit),
				id: tree_id?,
			}),
		})
	}

	pub(crate) fn read(
		place: &ProjectPlace,
		target: &Target,
		ledger: &DraftLedger,
		source: &ListingSource,
	) -> Result<Self, OpenError> {
		let git = place.git.as_ref();
		match target {
			Target::Commit(revision) => Self::of_commit(needed(git)?, revision),
			Target::Index(file) => {
				let repository = needed(git)?;
				Self::standing(git, || staged(repository, file.as_deref()))
			}
			Target::Message(_) | Target::Worktree => Self::standing(git, || {
				Ok(Listed {
					absent_list: Vec::new(),
					listing: disk_listing(git.map(|found| (found, source)), &place.root, ledger)?,
					tree_id: None,
				})
			}),
		}
	}

	fn standing(
		git: Option<&Git<'static>>,
		listed: impl FnOnce() -> Result<Listed, GitError>,
	) -> Result<Self, OpenError> {
		let known = || {
			both(
				|| git.map_or(Ok(None), Git::branch),
				|| git.map_or(Ok(None), Git::head),
			)
		};
		let ((branch, head), found) = both(known, listed);
		let known_listing = found?;
		Ok(Self {
			absent_list: known_listing.absent_list,
			branch: branch?,
			head: head?,
			listing: known_listing.listing,
			judged: known_listing
				.tree_id
				.map(|id| JudgedTree { commit: None, id }),
		})
	}
}

pub(crate) fn known_commit(git: &Git<'static>, revision: &str) -> Result<ObjectId, OpenError> {
	let unknown = || OpenError::usage(&format!("unknown revision '{revision}'"));
	match git.commit(revision) {
		Ok(found) => found.ok_or_else(unknown),
		Err(_) if git.head().is_ok() => Err(unknown()),
		Err(error) => Err(error.into()),
	}
}

pub(crate) fn needed<'place>(
	git: Option<&'place Git<'static>>,
) -> Result<&'place Git<'static>, OpenError> {
	git.ok_or_else(without_repository)
}

fn staged(git: &Git<'static>, index_file: Option<&Path>) -> Result<Listed, GitError> {
	let tree_id =
		git.write_index(index_file)
			.map_err(|error| match git.index_tree(index_file) {
				Err(GitError::Unmerged { path }) => GitError::Unmerged { path },
				Err(_) | Ok(_) => error,
			})?;
	let ResolvedTree { absent_list, tree } = git.resolved_tree(&tree_id)?;
	Ok(Listed {
		absent_list,
		listing: tracked(tree),
		tree_id: Some(tree_id),
	})
}

pub(crate) const fn tracked(tree: Tree) -> WorktreeListing {
	WorktreeListing::new(tree, BTreeSet::new())
}
