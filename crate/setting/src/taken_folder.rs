use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use crate::project_view::ProjectView;
use crate::work_folder::config_folder_set;
use crate::{DirectoryRule, FileRule, UnitFolder};

const INVENTED_NAME_LIST: [&str; 2] = ["\u{1}", "\u{1}.\u{1}"];

pub(crate) fn taken_folder_set<'project>(
	file: &FileRule,
	unit: &UnitFolder,
	project: &ProjectView<'project>,
) -> BTreeSet<&'project Path> {
	let mut taken_set: BTreeSet<&Path> = project
		.path_list()
		.iter()
		.flat_map(|path| unit.marker_list.iter().filter_map(|name| name.folder(path)))
		.filter(|folder| takes_any_name(folder, |path| file.leaves_out(path)))
		.collect();
	let nearest_set = if unit.rule == DirectoryRule::Nearest {
		config_folder_set(&unit.marker_list, unit.rule, project, |folder| {
			folder.ancestors().any(|above| taken_set.contains(above))
		})
	} else {
		BTreeSet::new()
	};
	for path in project.path_list() {
		if taken_set.is_empty() {
			break;
		}
		let judging_list = judging_folder_list(path, &nearest_set);
		let is_waiting = judging_list.iter().any(|folder| taken_set.contains(folder));
		if is_waiting && !file.leaves_out(path) {
			taken_set.retain(|folder| !judging_list.contains(folder));
		}
	}
	taken_set
}

pub(crate) fn invented_list(folder: &Path) -> [PathBuf; 2] {
	INVENTED_NAME_LIST.map(|name| folder.join(name))
}

pub(crate) fn takes_any_name(folder: &Path, takes: impl Fn(&Path) -> bool) -> bool {
	invented_list(folder).iter().all(|path| takes(path))
}

fn judging_folder_list<'path>(
	path: &'path Path,
	nearest_set: &BTreeSet<PathBuf>,
) -> Vec<&'path Path> {
	let mut judging_list = Vec::new();
	for folder in path.ancestors().skip(1) {
		judging_list.push(folder);
		if nearest_set.contains(folder) {
			break;
		}
	}
	judging_list
}
