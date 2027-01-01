use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use crate::config_name::ConfigName;
use crate::project_view::ProjectView;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum DirectoryRule {
	Nearest,
	Outermost,
	#[default]
	Root,
}

impl DirectoryRule {
	pub(crate) const LIST: [(&'static str, Self); 3] = [
		("nearest", Self::Nearest),
		("outermost", Self::Outermost),
		("root", Self::Root),
	];
}

pub(crate) fn config_folder_set(
	config_list: &[ConfigName],
	rule: DirectoryRule,
	project: &ProjectView<'_>,
	is_kept: impl Fn(&Path) -> bool,
) -> BTreeSet<PathBuf> {
	if rule == DirectoryRule::Root {
		return BTreeSet::new();
	}
	let mut found_set = BTreeSet::new();
	let mut asked_list = Vec::new();
	for &file in project.path_list() {
		for name in config_list {
			if let Some(folder) = name.folder(file).filter(|folder| is_kept(folder)) {
				if name.table.is_none() {
					let _: bool = found_set.insert(folder.to_path_buf());
				} else {
					asked_list.push((name, file, folder));
				}
			}
		}
	}
	asked_list.retain(|&(_, _, folder)| !found_set.contains(folder));
	let asked_set: BTreeSet<&Path> = asked_list.iter().map(|&(_, file, _)| file).collect();
	let text_map: BTreeMap<PathBuf, String> = if asked_set.is_empty() {
		BTreeMap::new()
	} else {
		let text_list = project.text_list(|path| asked_set.contains(path));
		text_list.into_iter().collect()
	};
	found_set.extend(
		asked_list
			.into_iter()
			.filter(|&(name, file, _)| {
				text_map
					.get(file)
					.is_none_or(|text| name.table_in(text).is_there())
			})
			.map(|(_, _, folder)| folder.to_path_buf()),
	);
	if rule == DirectoryRule::Outermost {
		outermost(&found_set)
	} else {
		found_set
	}
}

pub(crate) fn nearest_of<'set>(
	folder_set: &'set BTreeSet<PathBuf>,
	file: &Path,
) -> Option<&'set Path> {
	file.ancestors()
		.skip(1)
		.find_map(|folder| folder_set.get(folder))
		.map(PathBuf::as_path)
}

fn outermost(folder_set: &BTreeSet<PathBuf>) -> BTreeSet<PathBuf> {
	folder_set
		.iter()
		.filter(|folder| nearest_of(folder_set, folder).is_none())
		.cloned()
		.collect()
}
