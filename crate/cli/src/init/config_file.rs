use std::fs;
use std::path::Path;

use toml::{Table, Value};

use super::command_line::is_store_path;
use super::repository_view::RepositoryView;

pub(crate) fn config_file(view: &RepositoryView, given: &str) -> Result<Option<String>, String> {
	let relative = given.strip_prefix("./").unwrap_or(given);
	if view.holds(Path::new(relative)) {
		return Ok(Some(relative.to_owned()));
	}
	if !is_store_path(given) {
		return Err(format!("its config {given} is not a tracked file"));
	}
	let outside = Path::new(given);
	if let Some(path) = view.same_content(outside).and_then(Path::to_str) {
		return Ok(Some(path.to_owned()));
	}
	let is_empty = fs::read_to_string(outside)
		.ok()
		.and_then(|text| text.parse::<Table>().ok())
		.is_some_and(|table| table.values().all(says_nothing));
	if is_empty {
		return Ok(None);
	}
	Err(
		"its config is only in the nix store: put it in a tracked file, name it with `config`"
			.to_owned(),
	)
}

fn says_nothing(value: &Value) -> bool {
	value
		.as_table()
		.is_some_and(|table| table.values().all(says_nothing))
}
