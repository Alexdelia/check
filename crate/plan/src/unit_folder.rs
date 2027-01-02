use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use setting::{Check, DirectoryRule, UnitFolder, UnitRule};
use tree::EntryKind;

use crate::survey::Survey;

const ROOT_NAME: &str = ".";
const SHOWN_COUNT: usize = 3;

pub(crate) fn outside_unit_text(check: &Check, survey: &Survey<'_>) -> Option<String> {
	let UnitRule::Directory(folder) = &check.unit else {
		return None;
	};
	if folder.rule != DirectoryRule::Outermost || check.folder_set.is_empty() {
		return None;
	}
	let outside_list: Vec<&Path> = survey
		.file_list
		.iter()
		.filter(|file| file.entry.kind != EntryKind::Submodule)
		.map(|file| file.path)
		.filter(|path| check.own_folder_of(path).is_none() && check.file.selects(path))
		.collect();
	let first = outside_list.first()?;
	let more = match outside_list.len().saturating_sub(1) {
		0 => String::new(),
		rest => format!(" +{rest}"),
	};
	Some(format!(
		"check.{name}: judges {shown}, {count} {noun} in none of them: {first}{more}; [check.{name}] directory = \".\" judges all",
		count = outside_list.len(),
		first = first.display(),
		shown = shown_folder_list(&check.folder_set),
		name = check.name,
		noun = if outside_list.len() == 1 {
			"file is"
		} else {
			"files are"
		},
	))
}

pub(crate) fn unit_folder_list<'view>(
	check: &'view Check,
	survey: &Survey<'view>,
) -> Vec<&'view Path> {
	let UnitRule::Directory(UnitFolder { marker_list, rule }) = &check.unit else {
		return Vec::new();
	};
	let marked_set: BTreeSet<&Path> = survey
		.file_list
		.iter()
		.filter(|file| file.entry.kind != EntryKind::Submodule)
		.flat_map(|file| marker_list.iter().filter_map(|name| name.folder(file.path)))
		.collect();
	check
		.folder_set
		.iter()
		.map(PathBuf::as_path)
		.filter(|folder| match rule {
			DirectoryRule::Nearest => marked_set.contains(folder),
			DirectoryRule::Outermost => {
				folder.as_os_str().is_empty() || marked_set.contains(folder)
			}
			DirectoryRule::Root => true,
		})
		.collect()
}

fn shown_folder_list(folder_set: &BTreeSet<PathBuf>) -> String {
	let shown_list: Vec<String> = folder_set
		.iter()
		.take(SHOWN_COUNT)
		.map(|folder| {
			if folder.as_os_str().is_empty() {
				ROOT_NAME.to_owned()
			} else {
				format!("{folder}/", folder = folder.display())
			}
		})
		.collect();
	let more = match folder_set.len().saturating_sub(SHOWN_COUNT) {
		0 => String::new(),
		rest => format!(" +{rest}"),
	};
	format!("{shown}{more}", shown = shown_list.join(", "))
}
