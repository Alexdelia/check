use std::path::Path;

use setting::Project;
use tree::{Base, Git, WorktreeListing};

use crate::base_search::BaseSearch;
use crate::project_reader::ProjectReader;
use crate::target_tree::{TargetTree, tracked};
use crate::{OpenError, OpenRequest, View};

#[derive(Debug)]
pub(crate) struct BaseReading {
	pub found: Option<FoundBase>,
	pub is_default_branch: bool,
	pub warning: Option<String>,
}

#[derive(Debug)]
pub(crate) struct FoundBase {
	pub base: Base,
	pub listing: WorktreeListing,
	pub project: Option<Project>,
}

impl BaseReading {
	pub(crate) fn new(
		request: &OpenRequest,
		target: &TargetTree,
		view: &View<'_>,
		reader: &ProjectReader<'_>,
		configured: Option<&str>,
		folder: &Path,
	) -> Result<Self, OpenError> {
		let search = BaseSearch::run(view.git, request, target, configured, reader.file)?;
		let found = match (view.git, search.base) {
			(Some(git), Some(base)) => Some(FoundBase::read(git, base, view, reader, folder)?),
			_ => None,
		};
		Ok(Self {
			found,
			is_default_branch: search.is_default_branch,
			warning: search.warning,
		})
	}
}

impl FoundBase {
	fn read(
		git: &Git<'static>,
		base: Base,
		target: &View<'_>,
		reader: &ProjectReader<'_>,
		folder: &Path,
	) -> Result<Self, OpenError> {
		let listing = tracked(git.resolved_tree_known(&base.commit, folder)?.tree);
		let project = if listing.tree == target.listing.tree {
			None
		} else {
			reader.project(&base_view(target, &listing)).ok()
		};
		Ok(Self {
			base,
			listing,
			project,
		})
	}
}

pub(crate) const fn base_view<'view>(
	target: &View<'view>,
	listing: &'view WorktreeListing,
) -> View<'view> {
	View {
		is_disk: false,
		listing,
		..*target
	}
}
