use std::collections::BTreeSet;
use std::os::unix::ffi::OsStrExt as _;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use environment::{CheckEnvironment, Place};
use setting::PartialExclude;
use trace::StampTable;
use workspace::{Target, Workspace};

use crate::PlanOption;
use crate::named_file::named_under_root;
use crate::unrecorded_path::UnrecordedPath;

const PRIVATE_FOLDER: &str = "/check-private-folder";

#[derive(Clone, Debug, Default)]
pub struct Basis {
	exclude: Arc<PartialExclude>,
	is_narrowed: bool,
	message: Option<PathBuf>,
	own_change_set: BTreeSet<PathBuf>,
	unrecorded: UnrecordedPath,
	variable_set: BTreeSet<PathBuf>,
}

impl Basis {
	pub(crate) fn exclude(&self) -> &PartialExclude {
		&self.exclude
	}

	pub(crate) const fn is_narrowed(&self) -> bool {
		self.is_narrowed
	}

	pub(crate) fn message(&self) -> Option<&Path> {
		self.message.as_deref()
	}

	pub(crate) fn new(
		workspace: &Workspace,
		environment: &CheckEnvironment,
		own_change_set: BTreeSet<PathBuf>,
		stamp_table: &Arc<StampTable>,
	) -> Self {
		let variable_list = environment.variable_list(&Place {
			home: Path::new(PRIVATE_FOLDER),
			link: Path::new(PRIVATE_FOLDER),
			root: &workspace.root,
			temporary: Path::new(PRIVATE_FOLDER),
		});
		let named = variable_list
			.iter()
			.flat_map(|(_, value)| named_under_root(value.as_bytes(), &workspace.root));
		Self {
			exclude: Arc::clone(&workspace.project.exclude),
			is_narrowed: false,
			message: message(workspace),
			own_change_set,
			unrecorded: UnrecordedPath::new(workspace, &variable_list, Arc::clone(stamp_table)),
			variable_set: named
				.chain(environment.project_program_list.iter().cloned())
				.collect(),
		}
	}

	pub(crate) const fn own_change_set(&self) -> &BTreeSet<PathBuf> {
		&self.own_change_set
	}

	pub(crate) const fn unrecorded(&self) -> &UnrecordedPath {
		&self.unrecorded
	}

	pub(crate) const fn variable_set(&self) -> &BTreeSet<PathBuf> {
		&self.variable_set
	}

	pub(crate) fn within(self, option: &PlanOption) -> Self {
		Self {
			is_narrowed: option.is_narrowed(),
			..self
		}
	}
}

pub(crate) fn message(workspace: &Workspace) -> Option<PathBuf> {
	match &workspace.target {
		Target::Commit(_) | Target::Index(_) | Target::Worktree => None,
		Target::Message(path) => Some(workspace.root.join(path)),
	}
}
