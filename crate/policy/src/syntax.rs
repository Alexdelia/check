use std::path::Path;

use serde::de::IgnoredAny;
use toml::de::DeTable;

use crate::file_name::{file_name, has_suffix};
use crate::line::line_list;
use crate::locator::{Location, Locator, column_after};
use crate::violation::Violation;

const DEVELOPMENT_CONTAINER_NAME_LIST: [&[u8]; 2] = [b".devcontainer.json", b"devcontainer.json"];

pub(crate) fn judge(path: &Path, content: &[u8]) -> Vec<Violation> {
	let parse: fn(&str) -> Option<Violation> = if has_suffix(path, ".toml") {
		toml_error
	} else if has_suffix(path, ".json") && !allows_comment(path) {
		json_error
	} else {
		return Vec::new();
	};
	let violation = match str::from_utf8(content) {
		Ok(text) => parse(text),
		Err(error) => Some(Violation::at(
			Locator::new(content).locate(error.valid_up_to()),
			"invalid UTF-8",
		)),
	};
	violation.into_iter().collect()
}

fn allows_comment(path: &Path) -> bool {
	let name = file_name(path);
	let in_editor_directory = path
		.parent()
		.and_then(Path::file_name)
		.is_some_and(|directory| directory == ".vscode");
	in_editor_directory
		|| DEVELOPMENT_CONTAINER_NAME_LIST.contains(&name)
		|| name.starts_with(b"tsconfig")
}

fn toml_error(text: &str) -> Option<Violation> {
	let error = DeTable::parse(text).err()?;
	let offset = error.span().map_or(0, |span| span.start);
	Some(Violation::at(
		Locator::new(text.as_bytes()).locate(offset),
		first_line(error.message()),
	))
}

fn json_error(text: &str) -> Option<Violation> {
	let error = serde_json::from_str::<IgnoredAny>(text).err()?;
	let line = u32::try_from(error.line()).unwrap_or(u32::MAX);
	let body = line_list(text.as_bytes())
		.find(|read| read.number == line)
		.map_or(&[][..], |read| read.body);
	let column = column_after(body.get(..error.column().saturating_sub(1)).unwrap_or(body));
	let described = error.to_string();
	let message = described
		.rsplit_once(" at line ")
		.map_or(described.as_str(), |(reason, _)| reason);
	Some(Violation::at(
		Location { column, line },
		first_line(message),
	))
}

fn first_line(message: &str) -> &str {
	message.lines().next().unwrap_or_default()
}
