use toml::de::DeTable;

use crate::SettingError;
use crate::entry::Entry;
use crate::merged::Merged;
use crate::source::Source;

const CONFIG_KEY: &str = "config";
const KEPT_KEY_LIST: [&str; 2] = ["minimum_version", "shell"];
const SHELL_KEY: &str = "shell";

pub(crate) fn verify_config_place(
	merged: &Merged<'_>,
	root: &Source,
	is_from_nix: bool,
) -> Result<(), SettingError> {
	let Some(entry) = merged.shell_map.get(CONFIG_KEY) else {
		return Ok(());
	};
	if entry.value.get_ref().as_bool() != Some(true) {
		return Ok(());
	}
	let file = root.path.display();
	if entry.key_place.source.path != root.path {
		Err(entry
			.key_error(format!("config = true counts only in {file}"))
			.with_help(format!("move it below [shell] in {file}")))
	} else if is_from_nix {
		Ok(())
	} else {
		Err(entry.key_error("the setting is written in nix, its dev shell was not asked"))
	}
}

pub(crate) fn verify_only_setting(
	root: (&Source, &DeTable<'_>),
	from_nix: (&Source, &DeTable<'_>),
) -> Result<(), SettingError> {
	let file = root.0.path.display();
	if let Some(entry) = Entry::list_of(root.0, root.1)
		.into_iter()
		.find(|entry| !KEPT_KEY_LIST.contains(&entry.key))
	{
		return Err(entry
			.key_error(format!(
				"2 settings: config = true takes the one written in nix, '{key}' stands here",
				key = entry.key
			))
			.with_help(format!(
				"move '{key}' into the setting of the flake, or take config = true out",
				key = entry.key
			)));
	}
	Entry::list_of(from_nix.0, from_nix.1)
		.into_iter()
		.find(|entry| entry.key == SHELL_KEY)
		.map_or(Ok(()), |entry| {
			Err(entry
				.key_error("the setting written in nix cannot choose its own dev shell")
				.with_help(format!("write [shell] in {file}")))
		})
}
