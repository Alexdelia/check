use std::io;
use std::path::Path;

use toml::{Table, Value};

use crate::{NixSource, ShellSetting, ShellSource};

const FLAKE_FILE: &str = "flake.nix";

#[must_use]
pub fn lenient_shell(
	file: &Path,
	read: &dyn Fn(&Path) -> io::Result<Option<String>>,
) -> ShellSetting {
	let table = read(file)
		.ok()
		.flatten()
		.and_then(|text| text.parse::<Table>().ok())
		.and_then(|document| document.get("shell").and_then(Value::as_table).cloned())
		.unwrap_or_default();
	let source = source(&table);
	let is_of_flake = matches!(&source, Some(ShellSource::Nix(nix)) if nix.file.is_none());
	ShellSetting {
		has_config: is_of_flake
			&& table
				.get("config")
				.and_then(Value::as_bool)
				.unwrap_or_default(),
		input_list: text_list(&table, "input"),
		pass_env_list: text_list(&table, "pass_env"),
		source,
	}
}

fn source(table: &Table) -> Option<ShellSource> {
	let nix = |file: Option<&str>| {
		ShellSource::Nix(NixSource {
			attribute: table
				.get("attribute")
				.and_then(Value::as_str)
				.map(str::to_owned),
			file: file.filter(|name| *name != FLAKE_FILE).map(str::to_owned),
		})
	};
	let word_list = text_list(table, "command");
	let command = (!word_list.is_empty()).then_some(ShellSource::Command(word_list));
	match table.get("nix") {
		Some(Value::Boolean(true) | Value::String(_)) if command.is_some() => None,
		Some(Value::Boolean(true)) => Some(nix(None)),
		Some(Value::String(file)) => Some(nix(Some(file))),
		_ => command,
	}
}

fn text_list(table: &Table, key: &str) -> Vec<String> {
	table
		.get(key)
		.and_then(Value::as_array)
		.into_iter()
		.flatten()
		.filter_map(Value::as_str)
		.map(str::to_owned)
		.collect()
}
