use std::collections::BTreeMap;
use std::path::Path;

use crate::entry::Entry;
use crate::project_view::ProjectView;
use crate::value_reader::{command, extra_glob_list, pass_env_list};
use crate::{NixSource, SettingError, ShellSetting, ShellSource};

pub(crate) const COMMAND_KEY: &str = "command";
const CONFIG_KEY: &str = "config";
pub(crate) const NIX_KEY: &str = "nix";
pub(crate) const NIX_KEY_LIST: [&str; 4] = ["attribute", CONFIG_KEY, "input", NIX_KEY];
pub(crate) const SHELL_KEY_LIST: [&str; 6] = [
	"attribute",
	COMMAND_KEY,
	CONFIG_KEY,
	"input",
	NIX_KEY,
	"pass_env",
];

const FLAKE_FILE: &str = "flake.nix";
const NIX_HELP: &str = "add nix = true";
const SOURCE_HELP: &str = "add nix = true, or command = [\"mise\", \"exec\", \"--\"]";

enum NixValue {
	File(String),
	Flake,
	Off,
}

#[derive(Clone, Copy)]
pub(crate) struct ShellTable<'table> {
	pub entry_map: &'table BTreeMap<&'table str, Entry<'table>>,
	pub view: &'table ProjectView<'table>,
}

impl ShellTable<'_> {
	fn entry(&self, key: &str) -> Option<&Entry<'_>> {
		self.entry_map.get(key)
	}

	fn nix(&self) -> Result<Option<NixValue>, SettingError> {
		self.entry(NIX_KEY)
			.map(|entry| match entry.value.get_ref().as_bool() {
				Some(true) => Ok(NixValue::Flake),
				Some(false) => Ok(NixValue::Off),
				None if entry.value.get_ref().is_str() => self.nix_file(entry),
				None => Err(entry.expected("true, false or a file such as 'shell.nix'")),
			})
			.transpose()
	}

	fn nix_file(&self, entry: &Entry<'_>) -> Result<NixValue, SettingError> {
		let path = entry.path()?;
		if path == Path::new(FLAKE_FILE) {
			return Ok(NixValue::Flake);
		}
		if path.ends_with(FLAKE_FILE) {
			return Err(entry
				.error("key 'nix' takes only the flake.nix of the root")
				.with_help(
					"command = [\"nix\", \"develop\", \"./<folder>\", \"--command\"] instead of nix",
				));
		}
		match self.view.read(&path) {
			Ok(Some(_)) => Ok(NixValue::File(entry.text()?)),
			Ok(None) => Err(entry.absent_file(&path, self.view)),
			Err(error) => Err(entry.error(format!(
				"cannot read '{path}': {error}",
				path = path.display()
			))),
		}
	}

	pub(crate) fn setting(&self) -> Result<ShellSetting, SettingError> {
		let nix = self.nix()?;
		let command = self.entry(COMMAND_KEY).map(command).transpose()?;
		self.verify(nix.as_ref(), command.is_some())?;
		let attribute = self.entry("attribute").map(Entry::text).transpose()?;
		let source = match nix {
			Some(NixValue::Flake) => Some(ShellSource::Nix(NixSource {
				attribute,
				file: None,
			})),
			Some(NixValue::File(file)) => Some(ShellSource::Nix(NixSource {
				attribute,
				file: Some(file),
			})),
			Some(NixValue::Off) | None => command.map(ShellSource::Command),
		};
		let has_config = self
			.entry(CONFIG_KEY)
			.map_or(Ok(false), |entry| flake_config(entry, source.as_ref()))?;
		Ok(ShellSetting {
			has_config,
			input_list: self
				.entry("input")
				.map_or(Ok(Vec::new()), extra_glob_list)?,
			pass_env_list: self
				.entry("pass_env")
				.map_or(Ok(Vec::new()), pass_env_list)?,
			source,
		})
	}

	fn verify(&self, nix: Option<&NixValue>, has_command: bool) -> Result<(), SettingError> {
		if let Some(entry) = self.entry(COMMAND_KEY)
			&& matches!(nix, Some(NixValue::File(_) | NixValue::Flake))
		{
			return Err(entry
				.key_error("[shell] has 'command' and 'nix': the programs come from 1 of them")
				.with_help("take 1 of the 2 lines out"));
		}
		let lonely = self
			.entry_map
			.values()
			.filter(|entry| !(has_command && entry.key == CONFIG_KEY))
			.find(|entry| nix.is_none() && NIX_KEY_LIST.contains(&entry.key));
		if let Some(entry) = lonely {
			return Err(needs(
				entry,
				"the key 'nix'",
				if has_command {
					"take the line out: it is for nix only"
				} else {
					NIX_HELP
				},
			));
		}
		match self.entry("pass_env") {
			Some(entry) if nix.is_none() && !has_command => {
				Err(needs(entry, "the key 'command' or 'nix'", SOURCE_HELP))
			}
			_ => Ok(()),
		}
	}
}

fn flake_config(entry: &Entry<'_>, source: Option<&ShellSource>) -> Result<bool, SettingError> {
	let is_wanted = entry.boolean()?;
	if is_wanted && !matches!(source, Some(ShellSource::Nix(nix)) if nix.file.is_none()) {
		return Err(entry
			.key_error("config = true needs the dev shell of a flake")
			.with_help("nix = true, or write the checks in this file"));
	}
	Ok(is_wanted)
}

fn needs(entry: &Entry<'_>, wanted: &str, help: &str) -> SettingError {
	entry
		.key_error(format!(
			"key '{key}' of [shell] needs {wanted}",
			key = entry.key
		))
		.with_help(help)
}
