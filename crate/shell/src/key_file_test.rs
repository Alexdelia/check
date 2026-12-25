use std::fs;

use crate::key_file::KeyFile;
use crate::test_support::ShellSandbox;

#[test]
fn profile_of_a_key_with_the_same_start_stays() {
	let sandbox = ShellSandbox::new();
	fs::create_dir_all(sandbox.directory()).unwrap();
	for key in ["key", "key2"] {
		sandbox.add_profile(key);
	}
	KeyFile::of(&sandbox.request("key")).remove_profile();
	assert_eq!(sandbox.name_list(), ["key2.profile", "key2.profile-7-link"]);
}
