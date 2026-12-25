use std::fs;
use std::path::Path;

use tempfile::TempDir;

use crate::clean_call_list;

fn argument_list(folder_list: &[&str], name_list: &[&str]) -> Vec<Vec<String>> {
	let folder = TempDir::new().unwrap();
	let target = folder.path().join("target");
	for name in folder_list {
		fs::create_dir_all(target.join(name)).unwrap();
	}
	let member_list: Vec<String> = name_list.iter().map(|name| (*name).to_owned()).collect();
	let shown = target.to_string_lossy().into_owned();
	clean_call_list(Path::new("/root"), &target, &member_list)
		.unwrap()
		.iter()
		.map(|call| {
			assert_eq!(call.directory(), Path::new("/root"));
			call.argv()
				.into_iter()
				.map(|part| part.to_string_lossy().replace(&shown, "TARGET"))
				.collect()
		})
		.collect()
}

#[test]
fn each_profile_and_platform_folder_gets_a_call_for_all_members() {
	let call_list = argument_list(
		&[
			"aarch64-unknown-linux-gnu/release/build",
			"debug/build",
			"doc/src",
			"fast/deps",
			"tmp",
		],
		&["two", "one", "two"],
	);
	let expected = |middle: &[&str]| {
		[
			"cargo",
			"clean",
			"--locked",
			"--target-dir",
			"TARGET",
			"--config",
			"build.build-dir=\"TARGET\"",
			"--profile",
		]
		.iter()
		.chain(middle)
		.chain(&["--package", "one", "--package", "two"])
		.map(|part| (*part).to_owned())
		.collect::<Vec<_>>()
	};
	assert_eq!(
		call_list,
		[
			expected(&["release", "--target", "aarch64-unknown-linux-gnu"]),
			expected(&["dev"]),
			expected(&["fast"]),
		]
	);
}

#[test]
fn nothing_to_clean_asks_nothing() {
	assert_eq!(argument_list(&[], &["one"]), Vec::<Vec<String>>::new());
	assert_eq!(
		argument_list(&["debug/build"], &[]),
		Vec::<Vec<String>>::new()
	);
}
