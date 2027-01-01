use std::iter;
use std::path::{Path, PathBuf};

use toml::{Table, Value};

use crate::manifest::{holds_workspace, workspace};
use crate::project_view::ProjectView;

const EDITION: &str = "edition";
const EDITION_WITHOUT_KEY: &str = "2015";
const LONGEST_CLIMB: usize = 32;

pub(crate) enum Declared {
	Edition(String),
	Inherited,
	Missing,
}

impl Declared {
	pub(crate) fn inherited<'table>(
		mut parent_list: impl Iterator<Item = &'table Table>,
		project: &ProjectView<'_>,
	) -> Option<String> {
		parent_list
			.find(|manifest| holds_workspace(manifest))
			.map_or_else(|| edition_above(project), workspace_edition)
	}

	pub(crate) fn read(manifest: &Table) -> Self {
		let Some(package) = manifest.get("package") else {
			return Self::Missing;
		};
		match package.get(EDITION) {
			None => Self::Edition(EDITION_WITHOUT_KEY.to_owned()),
			Some(Value::String(edition)) => Self::Edition(edition.clone()),
			Some(_) => Self::Inherited,
		}
	}
}

pub(crate) fn workspace_edition(manifest: &Table) -> Option<String> {
	workspace(manifest)?
		.get("package")?
		.get(EDITION)?
		.as_str()
		.map(str::to_owned)
}

fn edition_above(project: &ProjectView<'_>) -> Option<String> {
	let manifest = iter::successors(Some(PathBuf::from("..")), |folder| {
		Some(Path::new("..").join(folder))
	})
	.take(LONGEST_CLIMB)
	.filter_map(|folder| project.any_manifest(&folder))
	.find(holds_workspace)?;
	workspace_edition(&manifest)
}
