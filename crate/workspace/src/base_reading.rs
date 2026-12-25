use setting::Project;
use tree::{Base, Git, WorktreeListing};

use crate::base_search::BaseSearch;
use crate::loaded_project::loaded_project;
use crate::shared_content::SharedContent;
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
		place: Option<&Git<'static>>,
		request: &OpenRequest,
		target: &TargetTree,
		view: &View<'_>,
		shared: &SharedContent,
		configured: Option<&str>,
	) -> Result<Self, OpenError> {
		let search = BaseSearch::run(place, request, target, configured)?;
		let found = match (place, search.base) {
			(Some(git), Some(base)) => Some(FoundBase::read(git, base, view, shared)?),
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
		shared: &SharedContent,
	) -> Result<Self, OpenError> {
		let listing = tracked(git.resolved_tree(&base.commit)?.tree);
		let project = if listing.tree == target.listing.tree {
			None
		} else {
			loaded_project(&base_view(target, &listing), shared).ok()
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
