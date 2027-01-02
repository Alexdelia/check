use std::collections::{BTreeMap, BTreeSet};
use std::io;
use std::os::unix::ffi::OsStrExt as _;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use environment::{CheckEnvironment, Place};
use policy::{FileState, Policy};
use setting::{Check, Kind, PartialExclude};
use trace::StampTable;
use tree::Entry;
use workspace::{Target, Workspace};

use crate::PlanOption;
use crate::link_state::symlink_map;
use crate::message_form::message_form;
use crate::named_file::named_under_root;
use crate::unrecorded_path::UnrecordedPath;

const PRIVATE_FOLDER: &str = "/check-private-folder";

#[derive(Clone, Debug)]
pub(crate) struct JudgedMessage {
	pub path: PathBuf,
	pub state: FileState,
}

#[derive(Clone, Debug, Default)]
pub struct Basis {
	exclude: Arc<PartialExclude>,
	former_link_map: BTreeMap<PathBuf, Entry>,
	is_narrowed: bool,
	message: Option<JudgedMessage>,
	own_change_set: BTreeSet<PathBuf>,
	unrecorded: UnrecordedPath,
	variable_set: BTreeSet<PathBuf>,
}

impl Basis {
	pub(crate) fn exclude(&self) -> &PartialExclude {
		&self.exclude
	}

	pub(crate) const fn former_link_map(&self) -> &BTreeMap<PathBuf, Entry> {
		&self.former_link_map
	}

	pub(crate) const fn is_narrowed(&self) -> bool {
		self.is_narrowed
	}

	pub(crate) const fn message(&self) -> Option<&JudgedMessage> {
		self.message.as_ref()
	}

	pub(crate) fn new(
		workspace: &Workspace,
		check: &Check,
		environment: &CheckEnvironment,
		own_change_set: BTreeSet<PathBuf>,
		stamp_table: &Arc<StampTable>,
	) -> io::Result<Self> {
		let variable_list = environment.variable_list(&Place {
			home: Path::new(PRIVATE_FOLDER),
			link: Path::new(PRIVATE_FOLDER),
			root: &workspace.root,
			temporary: Path::new(PRIVATE_FOLDER),
		});
		let named = variable_list
			.iter()
			.flat_map(|(_, value)| named_under_root(value.as_bytes(), &workspace.root));
		Ok(Self {
			exclude: Arc::clone(&workspace.project.exclude),
			former_link_map: former_link_map(workspace, check),
			is_narrowed: false,
			message: judged_message(workspace, check)?,
			own_change_set,
			unrecorded: UnrecordedPath::new(workspace, &variable_list, Arc::clone(stamp_table)),
			variable_set: named
				.chain(environment.project_program_list.iter().cloned())
				.collect(),
		})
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

fn former_link_map(workspace: &Workspace, check: &Check) -> BTreeMap<PathBuf, Entry> {
	workspace
		.base
		.as_ref()
		.filter(|_| matches!(check.kind, Kind::Policy(Policy::Link)))
		.map_or_default(|base| symlink_map(base.tree.iter()))
}

fn judged_message(workspace: &Workspace, check: &Check) -> io::Result<Option<JudgedMessage>> {
	let Some(path) = message(workspace) else {
		return Ok(None);
	};
	let mut state = FileState::default();
	if matches!(check.kind, Kind::Policy(Policy::CommitMessage(_))) {
		state.message = message_form(workspace, &path)?;
	}
	Ok(Some(JudgedMessage { path, state }))
}

pub(crate) fn message(workspace: &Workspace) -> Option<PathBuf> {
	match &workspace.target {
		Target::Commit(_) | Target::Index(_) | Target::Worktree => None,
		Target::Message(path) => Some(workspace.root.join(path)),
	}
}
