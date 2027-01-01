use serde_json::Value;

use crate::document_list;

pub(crate) fn value_of(text: &str) -> Value {
	let document_list = document_list(text).expect(text);
	assert!(document_list.len() <= 1, "{text}: {document_list:?}");
	document_list.first().map_or(Value::Null, Value::from)
}
