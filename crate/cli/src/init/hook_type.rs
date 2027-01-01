use super::file_tag::is_every;
use super::known_hook::excluded_type_list;
use super::later_name::later_name_list;
use super::source_hook::SourceHook;
use super::tool_use::ToolOrigin;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct HookType {
	pub either_list: Vec<String>,
	pub every_list: Vec<String>,
	pub excluded_list: Vec<String>,
	pub later_name_list: Vec<String>,
	pub origin: ToolOrigin,
}

impl HookType {
	pub(super) fn of(hook: &SourceHook) -> Self {
		let manifest = hook.manifest();
		let names_type = hook.type_list.is_some() || hook.type_or_list.is_some();
		let is_excluding = manifest.is_some() && hook.excluded_type_list.is_none();
		let takes_later =
			manifest.is_some() && hook.type_or_list.is_none() && !narrows(hook.type_list.as_ref());
		Self {
			either_list: chosen(
				hook.type_or_list.as_ref(),
				hook.type_list.as_ref(),
				manifest.map_or(&[], |known| known.type_or_list),
			),
			every_list: chosen(
				hook.type_list.as_ref(),
				hook.type_or_list.as_ref(),
				manifest.map_or(&[], |known| known.type_list),
			),
			excluded_list: if is_excluding {
				owned(excluded_type_list(hook.repository_name()))
			} else {
				Vec::new()
			},
			later_name_list: if takes_later {
				later_name_list(hook)
			} else {
				Vec::new()
			},
			origin: if manifest.is_some() && !names_type {
				ToolOrigin::KnownHook
			} else {
				ToolOrigin::Hook
			},
		}
	}
}

fn chosen(
	given: Option<&Vec<String>>,
	other: Option<&Vec<String>>,
	of_manifest: &[&str],
) -> Vec<String> {
	match given {
		Some(type_list) => type_list.clone(),
		None if narrows(other) => Vec::new(),
		None => owned(of_manifest),
	}
}

fn narrows(type_list: Option<&Vec<String>>) -> bool {
	type_list
		.into_iter()
		.flatten()
		.any(|tag| !is_every(tag.as_str()))
}

fn owned(text_list: &[&str]) -> Vec<String> {
	text_list.iter().map(|&text| text.to_owned()).collect()
}
