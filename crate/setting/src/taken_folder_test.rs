use crate::FILE_NAME;
use crate::test_support::folder_preset::folder_check;
use crate::test_support::sample_load::load_repository;

const OWN: &str = "[check.a]\ncommand = [\"a\"]\nmarker = \"app.lock\"\n";

fn folder_list(setting: &str, file_list: &[&str]) -> Vec<String> {
	let list: Vec<(&str, &str)> = file_list.iter().map(|&name| (name, "")).collect();
	folder_check(setting, &list)
		.unwrap()
		.folder_set
		.iter()
		.map(|folder| folder.display().to_string())
		.collect()
}

fn setting_pair(exclude: &str) -> [String; 2] {
	[
		format!("exclude = [{exclude}]\n{OWN}"),
		format!("{OWN}exclude = [{exclude}]\n"),
	]
}

#[test]
fn folder_with_a_file_that_is_given_back_stays() {
	let root = ["app.lock", "notes.txt", "src/b.py"];
	for exclude in [
		r#""*", "!src/""#,
		r#""**", "!src/**""#,
		r#""*", "!*.py""#,
		"{ regex = '(^|/)[^./]+$' }",
		"{ regex = '^[^.]*$' }",
	] {
		for setting in setting_pair(exclude) {
			assert_eq!(folder_list(&setting, &root), [""], "{setting}");
		}
	}
	let below = [
		"one/app.lock",
		"one/gen/a.py",
		"one/src/b.py",
		"two/app.lock",
	];
	for exclude in [
		r#""one/**", "!one/src/**""#,
		r#""one/*", "!one/src/""#,
		r#""one/", "!one/src/b.py""#,
		r#""one/", "!app.lock""#,
		"{ regex = '^one/[^.]*$' }",
		"{ regex = '^one/(app|gen)' }",
	] {
		for setting in setting_pair(exclude) {
			assert_eq!(folder_list(&setting, &below), ["one", "two"], "{setting}");
		}
	}
}

#[test]
fn folder_with_no_file_left_goes() {
	let file_list = [
		"one/app.lock",
		"one/deep/app.lock",
		"one/deep/b.py",
		"one/src/b.py",
		"two/app.lock",
		"two/src/b.py",
	];
	for (exclude, expected) in [
		(r#""one/""#, &["two"][..]),
		(r#""one/**""#, &["two"]),
		("{ regex = '^one/' }", &["two"]),
		(r#""one/", "!two/""#, &["two"]),
		(r#""one/*", "!one/deep/""#, &["one", "one/deep", "two"]),
		(r#""one/*""#, &["one", "one/deep", "two"]),
		(r#""one/deep/""#, &["one", "two"]),
		(r#""*""#, &[]),
	] {
		for setting in setting_pair(exclude) {
			assert_eq!(folder_list(&setting, &file_list), expected, "{setting}");
		}
	}
}

#[test]
fn patterns_for_kinds_of_files_take_no_folder() {
	for file_list in [
		&["one/app.lock", "one/b.py"][..],
		&["one/app.lock"],
		&["one/app.lock", "one/LICENSE"],
	] {
		for exclude in [
			r#""*.lock", "*.py", "LICENSE""#,
			r"{ regex = '\.(lock|py)$' }, { regex = '(^|/)[^./]+$' }",
			r#""one/*.*", "LICENSE""#,
		] {
			for setting in setting_pair(exclude) {
				assert_eq!(folder_list(&setting, file_list), ["one"], "{setting}");
			}
		}
	}
}

#[test]
fn folder_that_stays_is_not_told_as_lost() {
	for setting in setting_pair(r#""*", "!src/""#) {
		let list = [
			(FILE_NAME, setting.as_str()),
			("app.lock", ""),
			("src/b.py", ""),
		];
		let warning_list = load_repository(&list).unwrap().warning_list;
		assert_eq!(warning_list, Vec::<String>::new(), "{setting}");
	}
}
