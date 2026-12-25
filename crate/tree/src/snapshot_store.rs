use std::fs;
use std::path::PathBuf;

use capture::Call;

use crate::git_env::{Config, INDEX_FILE};
use crate::removal::{emptied, removed, unlocked};
use crate::snapshot_leftover::remove_meaningful_leftover;
use crate::snapshot_repository::SnapshotRepository;
use crate::{EntryKind, Git, GitError, ObjectId, Tree};

const ATTRIBUTE_FILE_PATTERN: &str = ":(glob)**/.gitattributes";
pub(crate) const CONFIG_LIST: [Config; 9] = [
	("core.attributesFile", "/dev/null"),
	("core.autocrlf", "false"),
	("core.eol", "lf"),
	("core.fileMode", "true"),
	("core.ignoreStat", "false"),
	("core.sparseCheckout", "false"),
	("core.splitIndex", "false"),
	("core.symlinks", "true"),
	("submodule.recurse", "false"),
];
const NO_SYSTEM_ATTRIBUTE: &str = "GIT_ATTR_NOSYSTEM";

#[derive(Debug)]
pub(crate) struct SnapshotStore<'capture> {
	git: Git<'capture>,
	index: PathBuf,
	repository: SnapshotRepository<'capture>,
	root: PathBuf,
}

impl<'capture> SnapshotStore<'capture> {
	fn call(&self, argument_list: &[&str]) -> Call {
		self.git
			.steady_call_with(argument_list, &CONFIG_LIST)
			.env(INDEX_FILE, &self.index)
			.env(NO_SYSTEM_ATTRIBUTE, "1")
	}

	fn empty_submodule_list(&self, expected: &Tree) -> Result<(), GitError> {
		for (path, _) in expected
			.iter()
			.filter(|located| located.1.kind == EntryKind::Submodule)
		{
			GitError::at(&self.root.join(path), emptied)?;
		}
		Ok(())
	}

	fn fill(&self, tree: &ObjectId, expected: &Tree) -> Result<(), GitError> {
		remove_meaningful_leftover(&self.root, expected)?;
		let id = tree.to_string();
		if !self.has_attributes_of(&id)? {
			self.read_tree(&ObjectId::of_empty_tree(self.git.format()).to_string())?;
		}
		self.read_tree(&id)?;
		self.run(&["checkout-index", "--all", "--force", "--index"])?;
		self.run(&["clean", "-d", "-x", "--force", "--force", "--quiet"])?;
		self.empty_submodule_list(expected)?;
		self.repository.hold(tree, &self.index)
	}

	fn has_attributes_of(&self, tree: &str) -> Result<bool, GitError> {
		self.git
			.answer(&self.call(&[
				"diff-index",
				"--cached",
				"--quiet",
				tree,
				"--",
				ATTRIBUTE_FILE_PATTERN,
			]))
			.map(|same| same.is_some())
	}

	pub(crate) fn hold(&self, tree: &ObjectId, expected: &Tree) -> Result<(), GitError> {
		self.fill(tree, expected).or_else(|_| {
			self.wipe()?;
			self.fill(tree, expected)
		})
	}

	pub(crate) fn new(git: &Git<'capture>, root: PathBuf, index: PathBuf) -> Self {
		Self {
			git: git.with_root(root.clone()),
			index,
			repository: SnapshotRepository::new(git, &root),
			root,
		}
	}

	fn read_tree(&self, tree: &str) -> Result<(), GitError> {
		self.run(&["read-tree", "--reset", "-u", tree])
	}

	fn run(&self, argument_list: &[&str]) -> Result<(), GitError> {
		self.git.passed(&self.call(argument_list)).map(drop)
	}

	fn wipe(&self) -> Result<(), GitError> {
		GitError::at(&self.index, removed)?;
		GitError::at(&self.index.with_extension("lock"), removed)?;
		GitError::at(&self.root, |root| {
			unlocked(root)?;
			removed(root)?;
			fs::create_dir_all(root)
		})
	}
}
