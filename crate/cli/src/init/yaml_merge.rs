use serde_json::{Map, Value};

const MERGE_KEY: &str = "<<";

pub(super) fn put(map: &mut Map<String, Value>, name: String, value: Value) -> Option<()> {
	if name != MERGE_KEY {
		drop(map.insert(name, value));
		return Some(());
	}
	let source_list = if let Value::Array(source_list) = value {
		source_list
	} else {
		vec![value]
	};
	for source in source_list {
		let Value::Object(merged) = source else {
			return None;
		};
		for (known, inner) in merged {
			let _: &mut Value = map.entry(known).or_insert(inner);
		}
	}
	Some(())
}
