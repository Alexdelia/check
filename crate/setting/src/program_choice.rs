use std::iter;

use toml::{Table, Value};

const PRESENT_KEY_LIST: [&str; 2] = ["command", "format"];
const READ_KEY_LIST: [&str; 2] = ["enable", "preset"];

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct ProgramChoice {
	pub extend_list: Vec<String>,
	pub text: String,
}

impl ProgramChoice {
	#[must_use]
	pub fn read(document: &str) -> Self {
		let Ok(table) = document.parse::<Table>() else {
			return Self {
				extend_list: Vec::new(),
				text: document.to_owned(),
			};
		};
		let extend = table.get("extend");
		let check_map = table
			.get("check")
			.and_then(Value::as_table)
			.into_iter()
			.flatten()
			.map(|(name, check)| (name.clone(), Value::Table(chosen(check))))
			.collect();
		let read = ["extend", "preset"]
			.iter()
			.filter_map(|key| Some(((*key).to_owned(), table.get(*key)?.clone())))
			.chain(iter::once(("check".to_owned(), Value::Table(check_map))))
			.collect::<Table>();
		Self {
			extend_list: extend
				.and_then(Value::as_array)
				.into_iter()
				.flatten()
				.filter_map(Value::as_str)
				.map(str::to_owned)
				.collect(),
			text: read.to_string(),
		}
	}
}

fn chosen(check: &Value) -> Table {
	let read = READ_KEY_LIST
		.iter()
		.filter_map(|key| Some(((*key).to_owned(), check.get(key)?.clone())));
	let present = PRESENT_KEY_LIST
		.iter()
		.filter(|key| check.get(key).is_some())
		.map(|key| ((*key).to_owned(), Value::Boolean(true)));
	read.chain(present).collect()
}
