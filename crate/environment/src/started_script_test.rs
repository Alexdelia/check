use std::fs;

use tempfile::TempDir;

use crate::started_script::is_script;

#[test]
fn script_and_shim_start_something_else() {
	let folder = TempDir::new().unwrap();
	fs::create_dir_all(folder.path().join("shims")).unwrap();
	for (name, text, expected) in [
		("script", "#!/bin/sh\n", true),
		("binary", "\u{7f}ELF", false),
		("short", "#", false),
		("shims/tool", "\u{7f}ELF", true),
	] {
		let path = folder.path().join(name);
		fs::write(&path, text).unwrap();
		assert_eq!(is_script(&path), expected, "{name}");
	}
	assert!(!is_script(&folder.path().join("gone")));
}
