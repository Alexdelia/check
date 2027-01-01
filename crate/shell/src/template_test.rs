use std::ffi::{OsStr, OsString};
use std::fs;
use std::os::unix::ffi::OsStringExt as _;
use std::path::{Path, PathBuf};

use crate::known_path::KnownPath;
use crate::place::{Place, PlaceFolder};
use crate::template::Template;
use crate::test_support::ShellSandbox;
use crate::{ShellOrigin, ShellRequest};

const REPOSITORY: &str = "/a/repo";

fn known(path: &str) -> KnownPath {
	KnownPath::new(Place::Root, PathBuf::from(path))
}

fn in_root(template: &Template, root: &str) -> OsString {
	let folder = PlaceFolder::of(&ShellRequest {
		built_after: None,
		directory: Path::new("/d"),
		given_list: &[],
		key: "key",
		origin: ShellOrigin::Flake(None),
		program: None,
		root: Path::new(root),
		temporary: Path::new("/t"),
	});
	template.filled(&|place| folder.at(place))
}

fn moved(value: &str) -> OsString {
	in_root(
		&Template::of(OsStr::new(value), &[known(REPOSITORY)]),
		"/b/tree",
	)
}

#[test]
fn every_root_follows_the_current_one() {
	assert_eq!(moved("/a/repo"), "/b/tree");
	assert_eq!(
		moved("-I/a/repo/x -L/a/repo:/a/repo/y"),
		"-I/b/tree/x -L/b/tree:/b/tree/y"
	);
}

#[test]
fn root_inside_of_another_name_stays() {
	for value in [
		"/a/repository",
		"/a/repo-2/x",
		"/mnt/a/repo",
		"src/a/repo",
		"a/rep",
		"",
	] {
		assert_eq!(moved(value), value);
	}
}

#[test]
fn sibling_whose_name_continues_the_root_stays() {
	let sandbox = ShellSandbox::new();
	for name in ["repo copy", "repo,v2", "repo#1", "repo=x", "repo (2)"] {
		drop(sandbox.add_root(name));
	}
	let root = sandbox.root().to_str().unwrap();
	let known_list = [known(root)];
	let filled = |ending: &str| {
		let value = format!("{root}{ending}");
		let template = Template::of(OsStr::new(&value), &known_list);
		(in_root(&template, "/b"), OsString::from(value))
	};
	for ending in [
		" copy/x",
		" copy --flag",
		",v2/x",
		"#1/x",
		"=x",
		" (2):/bin",
	] {
		let (found, value) = filled(ending);
		assert_eq!(found, value);
	}
	for ending in [" --flag", ",/x", "#ci", " copying"] {
		assert_eq!(filled(ending).0, format!("/b{ending}").as_str());
	}
	fs::remove_dir_all(sandbox.root().with_file_name("repo copy")).unwrap();
	let value = format!("{root} copy");
	let template = Template::of(OsStr::new(&value), &[known(root)]);
	assert_eq!(in_root(&template, "/b"), "/b copy");
}

#[test]
fn non_utf8_value_survives_the_file() {
	let value = OsString::from_vec(b"\xff:/a/repo/\xfe".to_vec());
	let template = Template::of(&value, &[known(REPOSITORY)]);
	let text = serde_json::to_string(&template).unwrap();
	assert_eq!(
		text,
		r#"[{"literal":[255,58]},{"place":"root"},{"literal":[47,254]}]"#
	);
	let read: Template = serde_json::from_str(&text).unwrap();
	assert_eq!(
		in_root(&read, "/b"),
		OsString::from_vec(b"\xff:/b/\xfe".to_vec())
	);
}

#[test]
fn text_that_looks_like_a_placeholder_is_only_text() {
	let template = Template::of(OsStr::new("{root} root"), &[known("/a")]);
	assert!(!template.holds(Place::Root));
	assert_eq!(in_root(&template, "/b"), "{root} root");
}

#[test]
fn longest_known_path_wins() {
	let known_list = [
		known("/a"),
		KnownPath::new(Place::Temporary, PathBuf::from("/a/repo")),
	];
	let template = Template::of(OsStr::new("/a/repo/x:/a/x"), &known_list);
	assert_eq!(in_root(&template, "/b"), "/t/x:/b/x");
}
