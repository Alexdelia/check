use std::ffi::OsStr;
use std::fs;
use std::path::PathBuf;

use capture::Call;

use crate::git_env::{Config, INDEX_FILE};
use crate::record::{path_of, record_list};
use crate::removal::{emptied, removed, unlocked};
use crate::snapshot_leftover::{IGNORE_FILE_NAME, remove_meaningful_leftover};
use crate::{EntryKind, Git, GitError, ObjectId, Tree};

const ATTRIBUTE_FILE_PATTERN: &str = ":(glob)**/.gitattributes";
const CONFIG_LIST: [Config; 7] = [
	("core.attributesFile", "/dev/null"),
	("core.autocrlf", "false"),
	("core.eol", "lf"),
	("core.sparseCheckout", "false"),
	("core.splitIndex", "false"),
	("core.symlinks", "true"),
	("submodule.recurse", "false"),
];

#[derive(Debug)]
pub(crate) struct SnapshotStore<'capture> {
	git: Git<'capture>,
	index: PathBuf,
	root: PathBuf,
}

impl<'capture> SnapshotStore<'capture> {
	fn call(&self, argument_list: &[&str]) -> Call {
		self.git
			.steady_call_with(argument_list, &CONFIG_LIST)
			.env(INDEX_FILE, &self.index)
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
		self.remove_untracked()?;
		self.run(&["clean", "-d", "--force", "--quiet"])?;
		self.empty_submodule_list(expected)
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

	pub(crate) fn hold(
		&self,
		tree: &ObjectId,
		expected: &Tree,
		was_interrupted: bool,
	) -> Result<(), GitError> {
		if was_interrupted || !self.index.exists() {
			self.wipe()?;
		}
		self.fill(tree, expected).or_else(|_| {
			self.wipe()?;
			self.fill(tree, expected)
		})
	}

	pub(crate) fn new(git: &Git<'capture>, root: PathBuf, index: PathBuf) -> Self {
		Self {
			git: git.with_root(root.clone()),
			index,
			root,
		}
	}

	fn read_tree(&self, tree: &str) -> Result<(), GitError> {
		self.run(&["read-tree", "--reset", "-u", tree])
	}

	fn remove_untracked(&self) -> Result<(), GitError> {
		let list_call = self.call(&[
			"ls-files",
			"--others",
			"--exclude-per-directory=.gitignore",
			"-z",
		]);
		loop {
			let listed = self.git.passed(&list_call)?;
			let mut may_reveal_more = false;
			for path in record_list(&listed.stdout).map(path_of) {
				may_reveal_more |= path.file_name() == Some(OsStr::new(IGNORE_FILE_NAME));
				GitError::at(&self.root.join(path), removed)?;
			}
			if !may_reveal_more {
				return Ok(());
			}
		}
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
