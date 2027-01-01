use toml::{Table, Value};

const TASK_KEY: &str = "tasks";

#[must_use]
pub fn taskless_text(document: &str) -> String {
	document.parse::<Table>().map_or_else(
		|_| document.to_owned(),
		|table| text_list(&Value::Table(table)).join("\n"),
	)
}

fn text_list(value: &Value) -> Vec<String> {
	match value {
		Value::String(text) => vec![text.clone()],
		Value::Array(list) => list.iter().flat_map(text_list).collect(),
		Value::Table(table) => table
			.iter()
			.filter(|(key, _)| *key != TASK_KEY)
			.flat_map(|(_, inner)| text_list(inner))
			.collect(),
		Value::Boolean(_) | Value::Datetime(_) | Value::Float(_) | Value::Integer(_) => Vec::new(),
	}
}
