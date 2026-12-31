use serde::de::DeserializeOwned;
use serde_json::Value;
use yaml::{Node, Yaml};

pub(super) fn list_of<'yaml>(map: &'yaml Yaml, name: &str) -> Result<&'yaml [Yaml], String> {
	let found = map.get(name).ok_or_else(|| missing(map, name))?;
	found
		.list()
		.ok_or_else(|| format!("line {line}: `{name}`: expected a list", line = found.line))
}

pub(super) fn missing(map: &Yaml, name: &str) -> String {
	format!("line {line} holds no `{name}`", line = map.line)
}

pub(super) fn value_of<Found>(map: &Yaml, name: &str) -> Result<Option<Found>, String>
where
	Found: DeserializeOwned,
{
	map.get(name)
		.filter(|found| found.node != Node::Null)
		.map(|found| {
			Found::deserialize(Value::from(found))
				.map_err(|error| format!("line {line}: `{name}`: {error}", line = found.line))
		})
		.transpose()
}
