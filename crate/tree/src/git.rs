use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use capture::{Call, Capture, Captured};

use crate::git_call::{captured, configured_call};
use crate::git_env::{Config, STEADY_CONFIG_LIST};
use crate::known_listing::known_listing;
use crate::local_file_system::is_on_local_file_system;
use crate::{
	Base, BaseSource, ByteRule, GitError, ListingMemory, ObjectFormat, ObjectId, ResolvedTree,
	StagedFile, Tree, WorktreeListing,
};
use crate::{
	attribute, base, checkout_form, default_branch, discovery, index_state, kept_tree, last_change, reference,
	resolved_tree, revision, shown_file, stage, stored_form, stored_tree, submodule_file,
	unmoved_file, worktree,
};

const NO_ANSWER_CODE: i32 = 1;

#[derive(Clone)]
pub struct Git<'capture> {
	capture: &'capture dyn Capture,
	common_dir: PathBuf,
	directory: PathBuf,
	format: ObjectFormat,
	root: Option<PathBuf>,
	pub(crate) trusts_file_mode: OnceLock<bool>,
}

impl<'capture> Git<'capture> {
	pub(crate) fn answer(&self, call: &Call) -> Result<Option<Captured>, GitError> {
		let captured = captured(self.capture, call)?;
		match captured.code {
			Some(0) => Ok(Some(captured)),
			Some(NO_ANSWER_CODE) => Ok(None),
			_ => Err(GitError::failed(call, &captured)),
		}
	}

	pub(crate) fn at_root(&self, root: PathBuf) -> Self {
		Self {
			root: Some(root),
			..self.clone()
		}
	}

	pub fn base(
		&self,
		configured: Option<&str>,
		head: &ObjectId,
		source: BaseSource,
	) -> Result<Option<Base>, GitError> {
		base::base(self, configured, head, source)
	}

	pub fn branch(&self) -> Result<Option<String>, GitError> {
		revision::branch(self)
	}

	pub fn byte_rule_map(
		&self,
		tree: Option<&Tree>,
		path_list: &[&Path],
	) -> Result<BTreeMap<PathBuf, ByteRule>, GitError> {
		attribute::byte_rule_map(self, tree, path_list)
	}

	pub fn call(&self, argument_list: &[&str]) -> Result<Captured, GitError> {
		self.passed(&self.plain_call(argument_list))
	}

	#[must_use]
	pub(crate) const fn capture(&self) -> &'capture dyn Capture {
		self.capture
	}

	pub fn checkout_form(
		&self,
		index_file: Option<&Path>,
		file_list: &[StagedFile],
	) -> Result<Vec<Vec<u8>>, GitError> {
		checkout_form::checkout_form(self, index_file, file_list)
	}

	pub fn clean_id_list(&self, file_list: &[StagedFile]) -> Result<Vec<ObjectId>, GitError> {
		checkout_form::clean_id_list(self, file_list)
	}

	pub fn commit(&self, revision: &str) -> Result<Option<ObjectId>, GitError> {
		revision::commit(self, revision)
	}

	pub fn commit_tree(&self, commit: &ObjectId) -> Result<Tree, GitError> {
		stored_tree::commit_tree(self, commit)
	}

	#[must_use]
	pub fn common_dir(&self) -> &Path {
		&self.common_dir
	}

	pub(crate) fn configured_call(&self, config_list: &[Config], argument_list: &[&str]) -> Call {
		configured_call(&self.directory, self.root(), config_list, argument_list)
	}

	pub(crate) fn directory(&self) -> &Path {
		self.root().unwrap_or(&self.directory)
	}

	pub fn discover(
		capture: &'capture dyn Capture,
		start: &Path,
	) -> Result<Option<Self>, GitError> {
		discovery::from_environment(capture, start)
	}

	#[must_use]
	pub const fn format(&self) -> ObjectFormat {
		self.format
	}

	#[must_use]
	pub fn git_dir(&self) -> &Path {
		&self.directory
	}

	pub fn has_shown_file(&self, path: &Path) -> Result<bool, GitError> {
		shown_file::has_shown_file(self, path)
	}

	pub fn head(&self) -> Result<Option<ObjectId>, GitError> {
		revision::commit(self, "HEAD")
	}

	pub fn history_id(&self) -> Result<ObjectId, GitError> {
		reference::history_id(self)
	}

	#[must_use]
	pub fn index_state(&self, index_file: &Path) -> Option<ObjectId> {
		index_state::index_state(self, index_file)
	}

	pub fn index_tree(&self, index_file: Option<&Path>) -> Result<Tree, GitError> {
		stored_tree::index_tree(self, index_file)
	}

	pub fn is_default_branch(
		&self,
		configured: Option<&str>,
		branch: &str,
	) -> Result<bool, GitError> {
		default_branch::is_default_branch(self, configured, branch)
	}

	pub fn last_change(&self, revision: &str, path: &Path) -> Result<Option<ObjectId>, GitError> {
		last_change::last_change(self, revision, path)
	}

	pub(crate) const fn new(
		capture: &'capture dyn Capture,
		format: ObjectFormat,
		git_dir: PathBuf,
		common_dir: PathBuf,
		root: Option<PathBuf>,
	) -> Self {
		Self {
			capture,
			common_dir,
			directory: git_dir,
			format,
			root,
			trusts_file_mode: OnceLock::new(),
		}
	}

	pub(crate) fn passed(&self, call: &Call) -> Result<Captured, GitError> {
		let captured = captured(self.capture, call)?;
		if captured.passed() {
			Ok(captured)
		} else {
			Err(GitError::failed(call, &captured))
		}
	}

	pub(crate) fn plain_call(&self, argument_list: &[&str]) -> Call {
		self.configured_call(&[], argument_list)
	}

	pub fn resolved_tree(&self, commit: &ObjectId) -> Result<ResolvedTree, GitError> {
		resolved_tree::resolved_tree(self, commit)
	}

	pub fn resolved_tree_known(
		&self,
		commit: &ObjectId,
		folder: &Path,
	) -> Result<ResolvedTree, GitError> {
		kept_tree::resolved_tree(self, commit, folder)
	}

	#[must_use]
	pub fn root(&self) -> Option<&Path> {
		self.root.as_deref()
	}

	pub fn stage(
		&self,
		index_file: Option<&Path>,
		file_list: &[StagedFile],
	) -> Result<(), GitError> {
		stage::stage(self, index_file, file_list)
	}

	pub fn staged_change(
		&self,
		tree_id: &ObjectId,
		index_file: Option<&Path>,
	) -> Result<Option<PathBuf>, GitError> {
		stored_tree::staged_change(self, tree_id, index_file)
	}

	pub(crate) fn steady_call(&self, argument_list: &[&str]) -> Call {
		self.steady_call_with(argument_list, &[])
	}

	pub(crate) fn steady_call_with(&self, argument_list: &[&str], extra_list: &[Config]) -> Call {
		self.configured_call(
			&[STEADY_CONFIG_LIST.as_slice(), extra_list].concat(),
			argument_list,
		)
	}

	pub fn stored_form(&self, file_list: &[StagedFile]) -> Result<Vec<Vec<u8>>, GitError> {
		stored_form::stored_form(self, file_list)
	}

	pub fn submodule_file(&self, tree: &Tree, path: &Path) -> io::Result<Option<Vec<u8>>> {
		submodule_file::submodule_file(self, tree, path)
	}

	pub fn tree_id(&self, commit: &ObjectId) -> Result<ObjectId, GitError> {
		revision::tree_id(self, commit)
	}

	pub fn unmoved_map(
		&self,
		index_file: Option<&Path>,
		judged: &Tree,
		path_list: &[PathBuf],
	) -> Result<BTreeMap<PathBuf, Vec<u8>>, GitError> {
		unmoved_file::unmoved_map(self, index_file, judged, path_list)
	}

	pub fn unmoved_set(
		&self,
		judged: &Tree,
		path_list: &[PathBuf],
	) -> Result<BTreeSet<PathBuf>, GitError> {
		unmoved_file::unmoved_set(self, judged, path_list)
	}

	#[must_use]
	pub(crate) fn with_root(&self, root: PathBuf) -> Self {
		Self::new(
			self.capture,
			self.format,
			self.common_dir.clone(),
			self.common_dir.clone(),
			Some(root),
		)
	}

	pub fn worktree_tree(&self) -> Result<WorktreeListing, GitError> {
		worktree::listed_tree(self, None, None)
	}

	pub fn worktree_tree_known(
		&self,
		memory: &ListingMemory<'_>,
	) -> Result<WorktreeListing, GitError> {
		known_listing(self, memory, &is_on_local_file_system)
	}

	pub fn write_index(&self, index_file: Option<&Path>) -> Result<ObjectId, GitError> {
		stored_tree::write_index(self, index_file)
	}
}

impl fmt::Debug for Git<'_> {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		f.debug_struct("Git")
			.field("common_dir", &self.common_dir)
			.field("format", &self.format)
			.field("git_dir", &self.directory)
			.field("root", &self.root)
			.finish_non_exhaustive()
	}
}
