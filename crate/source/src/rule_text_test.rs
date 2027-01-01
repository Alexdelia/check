use std::fs;
use std::path::Path;

use crate::RULE_TEXT;

const WITHOUT_RULE_LIST: [&str; 4] = ["lib.rs", "rule_text.rs", "test_support", "test_support.rs"];

#[test]
fn text_of_every_file_that_decides_is_told() {
	let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
	let mut count = 0_usize;
	for entry in fs::read_dir(folder).unwrap() {
		let path = entry.unwrap().path();
		let name = path.file_name().unwrap().to_str().unwrap();
		if name.ends_with("_test.rs") || WITHOUT_RULE_LIST.contains(&name) {
			continue;
		}
		assert!(
			RULE_TEXT.contains(&fs::read_to_string(&path).unwrap()),
			"{name}"
		);
		count = count.saturating_add(1);
	}
	assert!(count > 5);
}
