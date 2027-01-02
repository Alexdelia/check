use crate::configured_value;
use crate::test_support::Repository;

#[test]
fn the_last_value_of_a_setting_is_told_byte_for_byte() {
	let repository = Repository::new();
	repository.run(&["config", "--add", "check.example", "%"]);
	repository.run(&["config", "--add", "check.example", ";\n"]);
	let git = repository.git();
	assert_eq!(
		configured_value(&git, "check.example").unwrap(),
		Some(b";\n".to_vec())
	);
	assert_eq!(configured_value(&git, "commit.cleanup").unwrap(), None);
}
