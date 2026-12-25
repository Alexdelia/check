use std::collections::BTreeMap;
use std::path::Path;

use setting::{Project, ShellSetting};
use tree::Tree;

use crate::BaseDefinition;
use crate::base_reading::FoundBase;
use crate::project_path::project_path;

#[derive(Debug)]
pub(crate) struct BaseProject {
	pub definition: BaseDefinition,
	pub shell: ShellSetting,
}

impl BaseProject {
	pub(crate) fn new(found: &FoundBase, target: &Tree, project: &Project) -> Self {
		let base = &found.listing.tree;
		if base == target {
			return Self {
				definition: BaseDefinition::Same,
				shell: project.shell.clone(),
			};
		}
		let Some(loaded) = &found.project else {
			return Self {
				definition: BaseDefinition::Unknown,
				shell: ShellSetting::default(),
			};
		};
		let definition_map = definition_map(loaded);
		let is_same = has_same_source(base, target, project)
			&& definition_map == self::definition_map(project);
		Self {
			definition: if is_same {
				BaseDefinition::Same
			} else {
				BaseDefinition::Changed(definition_map)
			},
			shell: loaded.shell.clone(),
		}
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
