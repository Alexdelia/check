use std::path::{Path, PathBuf};

use setting::ShellSetting;

use crate::shell_source::FLAKE_FILE_LIST;
use crate::target_tree::TargetTree;

fn absent_warning(absent_list: &[PathBuf]) -> Option<String> {
	if absent_list.is_empty() {
		return None;
	}
	let name_list: Vec<String> = absent_list
		.iter()
		.map(|path| path.display().to_string())
		.collect();
	let named = name_list.join(" ");
	Some(format!(
		"submodule {named} judged as an empty folder, its commit is not here: git submodule update --init --recursive"
	))
}

pub(crate) fn target_warning_list(target: &TargetTree, setting: &ShellSetting) -> Vec<String> {
	untracked_warning(target, setting)
		.into_iter()
		.chain(absent_warning(&target.absent_list))
		.collect()
}

fn untracked_warning(target: &TargetTree, setting: &ShellSetting) -> Option<String> {
	let untracked_list: Vec<&str> = FLAKE_FILE_LIST
		.into_iter()
		.filter(|name| setting.uses_nix() && target.listing.untracked_set.contains(Path::new(name)))
		.collect();
	untracked_list.first().map(|first| {
		format!(
			"{first} is not tracked by git: git add --intent-to-add {list}",
			list = untracked_list.join(" ")
		)
	})
}
