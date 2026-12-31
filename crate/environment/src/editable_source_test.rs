use std::fs;
use std::path::PathBuf;

use crate::editable_source::EditableSource;
use crate::test_support::Sandbox;

const SITE: &str = "work/one/.venv/lib/python3.13/site-packages";

fn found(file: &str, text: &str) -> Vec<PathBuf> {
	found_in(&[(file, text)])
}

fn found_in(file_list: &[(&str, &str)]) -> Vec<PathBuf> {
	let mut sandbox = Sandbox::new();
	sandbox.root = sandbox.path("work/one");
	for folder in ["src", "a b"] {
		fs::create_dir_all(sandbox.root.join(folder)).unwrap();
	}
	fs::create_dir_all(sandbox.path("work/one-more")).unwrap();
	let environment = sandbox.python("work/one/.venv");
	for (file, text) in file_list {
		drop(sandbox.write(
			&format!("{SITE}/{file}"),
			&text.replace("{root}", sandbox.root.to_str().unwrap()),
		));
	}
	EditableSource {
		environment: &environment,
		worktree: &sandbox.root,
	}
	.find_list(&environment.join("lib"))
}

#[test]
fn each_kind_of_editable_install_is_seen() {
	for (file, text, inside) in [
		("own.pth", "# a\n{root}/src", "src"),
		("own.pth", "../../../../src\r\n", "src"),
		("own.pth", "{root}\n", ""),
		("own.pth", "import x; x('{root}/build/own')\n", "build/own"),
		(
			"__editable___own_finder.py",
			"MAPPING = {'own': '{root}/src/own'}\n",
			"src/own",
		),
		(
			"own-1.dist-info/direct_url.json",
			"{\"dir_info\": {\"editable\": true}, \"url\": \"file://{root}/a%20b\"}",
			"a b",
		),
	] {
		assert_eq!(found(file, text), [PathBuf::from(inside)], "{file} {text}");
	}
}

#[test]
fn other_installs_are_not() {
	for (file, text) in [
		("own.pth", "{root}-more\n"),
		("own.pth", "{root}/absent\n"),
		("own.pth", "{root}/.venv/lib\n"),
		("own.py", "PLACE = '{root}-more/src'\n"),
		("own.py", "PLACE = '{root}/.venv/bin'\n"),
		("own.txt", "{root}/src\n"),
		(
			"own-1.dist-info/direct_url.json",
			"{\"dir_info\": {}, \"url\": \"file://{root}/src\"}",
		),
	] {
		assert_eq!(found(file, text), Vec::<PathBuf>::new(), "{file} {text}");
	}
}

#[test]
fn every_source_is_named_and_the_project_only_when_nothing_else_is() {
	const ORIGIN: &str = "{\"dir_info\": {\"editable\": true}, \"url\": \"file://{root}\"}";
	let record = "my_own-1.dist-info/direct_url.json";
	let all = [
		("__editable__.My.Own-1.pth", "{root}/src\n{root}/a b\n"),
		(record, ORIGIN),
	];
	assert_eq!(found_in(&all), [PathBuf::from("a b"), PathBuf::from("src")]);
	let other = [("other.pth", "{root}/src\n"), (record, ORIGIN)];
	assert_eq!(found_in(&other), [PathBuf::new(), PathBuf::from("src")]);
}
