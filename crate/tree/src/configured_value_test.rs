use std::ffi::OsString;

use crate::test_support::Repository;
use crate::{configured_flag, configured_value_list};

#[test]
fn every_value_of_a_setting_is_told_byte_for_byte_in_the_order_git_reads_it() {
	let repository = Repository::new();
	repository.run(&["config", "check.second", "%"]);
	repository.run(&["config", "check.first", ";\n"]);
	repository.run(&["config", "other.first", "a"]);
	let git = repository.git();
	let given = [(
		OsString::from("GIT_CONFIG_PARAMETERS"),
		OsString::from("'check.second'='a b'"),
	)];
	let own_list = [
		("check.second".to_owned(), b"%".to_vec()),
		("check.first".to_owned(), b";\n".to_vec()),
	];
	assert_eq!(
		configured_value_list(&git, "^check\\.", &[]).unwrap(),
		own_list
	);
	assert_eq!(
		configured_value_list(&git, "^check\\.", &given).unwrap(),
		[
			own_list.as_slice(),
			&[("check.second".to_owned(), b"a b".to_vec())]
		]
		.concat()
	);
	assert_eq!(
		configured_value_list(&git, "^none\\.", &[]).unwrap(),
		Vec::new()
	);
}

#[test]
fn a_flag_is_read_in_every_spelling() {
	let repository = Repository::new();
	repository.run(&["config", "check.off", "no"]);
	repository.run(&["config", "check.on", "1"]);
	let git = repository.git();
	assert_eq!(configured_flag(&git, "check.off").unwrap(), Some(false));
	assert_eq!(configured_flag(&git, "check.on").unwrap(), Some(true));
	assert_eq!(configured_flag(&git, "check.none").unwrap(), None);
}
