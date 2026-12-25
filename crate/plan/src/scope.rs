use std::collections::BTreeSet;
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};

use tree::Tree;
use workspace::Workspace;

use crate::PlanOption;
use crate::repo_path::inside;

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Scope {
	pub base: Option<String>,
	pub touched_set: BTreeSet<PathBuf>,
	pub whole: Option<Whole>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Whole {
	DefaultBranch,
	Full,
	NoBase,
	NoGit,
}

impl Scope {
	#[must_use]
	pub fn is_empty(&self) -> bool {
		self.whole.is_none() && self.touched_set.is_empty()
	}

	pub(crate) fn of(workspace: &Workspace, option: &PlanOption) -> io::Result<Self> {
		let tree = &workspace.listing.tree;
		let base = workspace.base.as_ref();
		if option.path_list.is_empty() {
			let empty = Tree::default();
			return Ok(Self {
				base: base.map(|found| found.name.clone()),
				touched_set: tree.difference(base.map_or(&empty, |found| &found.tree)),
				whole: whole(workspace, option),
			});
		}
		let tree_list: Vec<&Tree> = [Some(tree), base.map(|found| &found.tree)]
			.into_iter()
			.flatten()
			.collect();
		let mut touched_set = BTreeSet::new();
		for path in &option.path_list {
			touched_set.extend(named_file_list(&tree_list, path)?);
		}
		Ok(Self {
			base: None,
			touched_set,
			whole: None,
		})
	}
}

fn named_file_list(tree_list: &[&Tree], named: &Path) -> io::Result<Vec<PathBuf>> {
	let Some(start) = inside(Path::new(""), named) else {
		return Err(matches_nothing(named));
	};
	let found: Vec<PathBuf> = tree_list
		.iter()
		.flat_map(|tree| tree.iter())
		.filter(|(path, _)| path.starts_with(&start))
		.map(|(path, _)| path.to_path_buf())
		.collect();
	if found.is_empty() {
		Err(matches_nothing(named))
	} else {
		Ok(found)
	}
}

fn matches_nothing(named: &Path) -> io::Error {
	io::Error::new(
		ErrorKind::InvalidInput,
		format!(
			"no file of the project is at '{path}'",
			path = named.display()
		),
	)
}

const fn whole(workspace: &Workspace, option: &PlanOption) -> Option<Whole> {
	if option.full {
		Some(Whole::Full)
	} else if workspace.is_default_branch {
		Some(Whole::DefaultBranch)
	} else if workspace.base.is_some() {
		None
	} else if workspace.git.is_none() {
		Some(Whole::NoGit)
	} else {
		Some(Whole::NoBase)
	}
}
