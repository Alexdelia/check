use crate::tool::json_key::{ROLE_LIST, Role};

#[test]
fn every_key_is_found_in_any_spelling() {
	assert!(ROLE_LIST.is_sorted_by_key(|(name, _)| *name));
	for (key, role) in [
		("startLine", Role::Line),
		("start_line_no", Role::Line),
		("Line-Number", Role::Line),
		("filePath", Role::File),
		("primary_label", Role::Place),
		("lin", Role::None),
		("", Role::None),
	] {
		assert_eq!(Role::of(key), role, "{key}");
	}
}
