use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use setting::{Project, ShellSetting};
use tree::Tree;

use crate::base_reading::{FoundBase, base_view};
use crate::followed_link::is_held;
use crate::project_path::project_path;
use crate::{BaseDefinition, View};

#[derive(Debug)]
pub(crate) struct BaseProject {
	pub definition: BaseDefinition,
	pub path_set_map: BTreeMap<String, Arc<BTreeSet<PathBuf>>>,
	pub shell: ShellSetting,
}

impl BaseProject {
	pub(crate) fn new(found: &FoundBase, view: &View<'_>, project: &Project) -> Self {
		let is_same_tree = found.listing.tree == view.listing.tree;
		Self {
			definition: definition(found, view, project, is_same_tree),
			path_set_map: found.project.as_ref().map_or_default(path_set_map),
			shell: match &found.project {
				Some(loaded) => loaded.shell.clone(),
				None if is_same_tree => project.shell.clone(),
				None => ShellSetting::default(),
			},
		}
	}
}

fn definition(
	found: &FoundBase,
	view: &View<'_>,
	project: &Project,
	is_same_tree: bool,
) -> BaseDefinition {
	if !holds_every_source(view, project) {
		return BaseDefinition::Unknown;
	}
	if is_same_tree {
		return BaseDefinition::Same;
	}
	let base_view = base_view(view, &found.listing);
	let Some(loaded) = found
		.project
		.as_ref()
		.filter(|loaded| holds_every_source(&base_view, loaded))
	else {
		return BaseDefinition::Unknown;
	};
	let definition_map = definition_map(loaded);
	if has_same_source(&found.listing.tree, &view.listing.tree, project)
		&& definition_map == self::definition_map(project)
	{
		BaseDefinition::Same
	} else {
		BaseDefinition::Changed(definition_map)
	}
}

fn definition_map(project: &Project) -> BTreeMap<String, String> {
	project
		.check_list
		.iter()
		.map(|check| (check.name.clone(), check.definition()))
		.collect()
}

fn has_same_source(base: &Tree, target: &Tree, project: &Project) -> bool {
	project
		.source_list
		.iter()
		.filter_map(|path| project_path(Path::new(""), path))
		.all(|path| base.get(&path) == target.get(&path))
}

fn holds_every_source(view: &View<'_>, project: &Project) -> bool {
	project
		.source_list
		.iter()
		.all(|path| is_held(view, path).unwrap_or(false))
}

fn path_set_map(project: &Project) -> BTreeMap<String, Arc<BTreeSet<PathBuf>>> {
	project
		.check_list
		.iter()
		.filter_map(|check| {
			Some((
				check.name.clone(),
				Arc::clone(check.file.path_set.as_ref()?),
			))
		})
		.collect()
}
