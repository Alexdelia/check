use std::collections::BTreeSet;
use std::path::Path;

use crate::FileRule;
use crate::config_name::ConfigName;
use crate::project_view::ProjectView;

const INVENTED_NAME_LIST: [&str; 2] = ["\u{1}", "\u{1}.\u{1}"];

pub(crate) fn taken_folder_set<'project>(
	file: &FileRule,
	marker_list: &[ConfigName],
	project: &ProjectView<'project>,
) -> BTreeSet<&'project Path> {
	let path_list = project.path_list();
	let mut taken_set: BTreeSet<&Path> = path_list
		.iter()
		.flat_map(|path| marker_list.iter().filter_map(|name| name.folder(path)))
		.collect();
	taken_set.retain(|folder| takes_any_name(folder, |path| file.leaves_out(path)));
	for path in path_list {
		if taken_set.is_empty() {
			break;
		}
		let above_list: Vec<&Path> = path
			.ancestors()
			.skip(1)
			.filter(|folder| taken_set.contains(folder))
			.collect();
		if !above_list.is_empty() && !file.leaves_out(path) {
			taken_set.retain(|folder| !above_list.contains(folder));
		}
	}
	taken_set
}

pub(crate) fn takes_any_name(folder: &Path, takes: impl Fn(&Path) -> bool) -> bool {
	INVENTED_NAME_LIST
		.iter()
		.all(|name| takes(&folder.join(name)))
}
