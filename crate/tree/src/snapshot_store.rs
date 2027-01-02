use std::fs;
use std::path::{Path, PathBuf};

use capture::Call;

use crate::git_env::{Config, INDEX_FILE};
use crate::kept_state::kept_state_list;
use crate::removal::{emptied, removed, unlocked};
use crate::snapshot_leftover::remove_meaningful_leftover;
use crate::snapshot_repository::SnapshotRepository;
use crate::submodule_source::{SubmoduleSource, submodule_list};
use crate::{Git, GitError, ObjectId, Tree};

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
	source: Git<'capture>,
}

impl<'capture> SnapshotStore<'capture> {
	fn call(&self, argument_list: &[&str]) -> Call {
		snapshot_call(&self.git, &self.index, argument_list)
	}

	fn clean(&self, expected: &Tree) -> Result<(), GitError> {
		let kept_list = kept_state_list(expected);
		let mut argument_list = vec!["clean", "-d", "-x", "--force", "--force", "--quiet"];
		argument_list.extend(
			kept_list
				.iter()
				.flat_map(|kept| ["--exclude", kept.as_str()]),
		);
		self.run(&argument_list)
	}

	fn fill(&self, tree: &ObjectId, expected: &Tree) -> Result<(), GitError> {
		remove_meaningful_leftover(&self.root, expected)?;
		let id = tree.to_string();
		if !self.has_attributes_of(&id)? {
			self.read_tree(&ObjectId::of_empty_tree(self.git.format()).to_string())?;
		}
		self.read_tree(&id)?;
		self.run(&["checkout-index", "--all", "--force", "--index"])?;
		self.clean(expected)?;
		self.fill_submodule_list(expected)?;
		self.repository.hold(tree, &self.index)
	}

	fn fill_submodule_list(&self, expected: &Tree) -> Result<(), GitError> {
		let submodule_list = submodule_list(expected);
		if submodule_list.is_empty() {
			return Ok(());
		}
		let source = SubmoduleSource::new(&self.source, expected);
		for (number, (path, commit)) in submodule_list.iter().enumerate() {
			let folder = self.root.join(path);
			GitError::at(&folder, emptied)?;
			if let Some((git, tree)) = source.find(path, commit) {
				Self::with_head(&git, folder, self.index_with(&format!(".{number}")), true)
					.hold(commit, &tree)?;
			}
		}
		Ok(())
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

	fn index_with(&self, ending: &str) -> PathBuf {
		let mut name = self.index.clone().into_os_string();
		name.push(ending);
		PathBuf::from(name)
	}

	pub(crate) fn new(git: &Git<'capture>, root: PathBuf, index: PathBuf) -> Self {
		Self::with_head(git, root, index, false)
	}

	fn read_tree(&self, tree: &str) -> Result<(), GitError> {
		self.run(&["read-tree", "--reset", "-u", tree])
	}

	fn run(&self, argument_list: &[&str]) -> Result<(), GitError> {
		self.git.passed(&self.call(argument_list)).map(drop)
	}

	fn wipe(&self) -> Result<(), GitError> {
		GitError::at(&self.index, removed)?;
		GitError::at(&self.index_with(".lock"), removed)?;
		GitError::at(&self.root, |root| {
			unlocked(root)?;
			removed(root)?;
			fs::create_dir_all(root)
		})
	}

	fn with_head(git: &Git<'capture>, root: PathBuf, index: PathBuf, keeps_commit: bool) -> Self {
		Self {
			git: git.with_root(root.clone()),
			index,
			repository: SnapshotRepository::new(git, &root, keeps_commit),
			root,
			source: git.clone(),
		}
	}
}

pub(crate) fn snapshot_call(git: &Git<'_>, index: &Path, argument_list: &[&str]) -> Call {
	git.steady_call_with(argument_list, &CONFIG_LIST)
		.env(INDEX_FILE, index)
		.env(NO_SYSTEM_ATTRIBUTE, "1")
}
