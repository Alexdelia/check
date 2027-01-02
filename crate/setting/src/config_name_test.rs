use std::path::Path;

use crate::config_name::ConfigName;
use crate::config_table::ConfigTable;

fn is_there(name: &str, text: &str) -> bool {
	ConfigName::parse(name).table_in(text).is_there()
}

#[test]
fn name_marks_the_folder_it_lies_in() {
	let name = ConfigName::parse("dx/tool.toml#tool.x");
	assert_eq!(name.table.as_deref(), Some("tool.x"));
	assert_eq!(
		name.folder(Path::new("a/dx/tool.toml")),
		Some(Path::new("a"))
	);
	assert_eq!(name.folder(Path::new("dx/tool.toml")), Some(Path::new("")));
	assert_eq!(name.folder(Path::new("a/tool.toml")), None);
}

#[test]
fn shared_file_counts_with_its_table() {
	for (name, text, expected) in [
		("a.toml#tool.x", "[tool.x]\n", true),
		("a.toml#tool.x", "[tool.x.inner]\na = 1\n", true),
		("a.toml#tool.x", "\u{feff}[tool]\nx = {}\n", true),
		("a.toml#tool.x", "[tool.xy]\n", false),
		("a.toml#tool.x", "", false),
		("a.toml#tool.x", "[tool.", true),
		("a.json#x", "{\"x\": \"./shared\"}", true),
		("a.json#x", "{\"y\": 1}", false),
		("a.json#x", "{", true),
		("a.cfg#x", "[y]\n[x]\n", true),
		("a.cfg#x", "[ x ]\n", true),
		("a.cfg#x", "[x:sub]\n", true),
		("a.cfg#x", "[xy]\n# [x]\n", false),
		("a.cfg#x", "[y]\nkey =\n  [x]\n", false),
		("a.cfg", "", true),
		(
			".editorconfig#[shell]",
			"root = true\n[[shell]]\nindent_size = 2\n",
			true,
		),
		(".editorconfig#[shell]", "[shell]\n", false),
		(".editorconfig#*.sh", "[*.sh]\n", true),
	] {
		assert_eq!(is_there(name, text), expected, "{name}: {text}");
	}
}

#[test]
fn key_names_something_when_it_holds_a_value() {
	let names = |name: &str, text: &str| {
		ConfigName::parse(name)
			.table_in(text)
			.names(&["files".to_owned()])
	};
	assert!(names("a.toml#x", "[x]\nfiles = \"src\"\n"));
	assert!(names("a.toml#x", "[x]\nfiles = [\"src\"]\n"));
	assert!(!names("a.toml#x", "[x]\nfiles = []\n"));
	assert!(!names("a.toml#x", "[x]\n[y]\nfiles = \"src\"\n"));
	assert!(!names("a.toml#x", "[x"));
	assert!(names("a.ini#x", "[x]\nfiles =\n  src,\n  test\n"));
	assert!(names("a.ini#x", "[x]\nfiles: src\n"));
	assert!(!names("a.ini#x", "[x]\nfiles =\n[y]\nfiles = src\n"));
}

#[test]
fn list_of_a_key_is_read() {
	let table =
		ConfigName::parse("a.toml#x").table_in("[x]\none = \"a\"\nmany = [\"a\", 1, \"b\"]\n");
	assert_eq!(table.text_list("one"), ["a"]);
	assert_eq!(table.text_list("many"), ["a", "b"]);
	assert_eq!(table.text_list("gone"), [""; 0]);
	assert_eq!(ConfigTable::Unread.text_list("one"), [""; 0]);
}
