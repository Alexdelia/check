use std::io;
use std::path::Path;

use toml::{Table, Value};

use crate::ShellSetting;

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
	ShellSetting {
		attribute: table
			.get("attribute")
			.and_then(Value::as_str)
			.map(str::to_owned),
		input_list: table
			.get("input")
			.and_then(Value::as_array)
			.into_iter()
			.flatten()
			.filter_map(Value::as_str)
			.map(str::to_owned)
			.collect(),
		nix: table
			.get("nix")
			.and_then(Value::as_bool)
			.unwrap_or_default(),
	}
}
