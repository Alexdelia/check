use std::path::PathBuf;

use crate::test_support::module_sample::{sample, walked};

#[test]
fn module_file_lies_beside_or_in_a_folder() {
	let tree = sample(&[
		("src/lib.rs", "mod a; mod b; mod absent;"),
		("src/a.rs", "mod c; mod inline { mod d; }"),
		("src/a/c.rs", ""),
		("src/a/inline/d.rs", ""),
		("src/b/mod.rs", "mod e;"),
		("src/b/e.rs", ""),
		("src/orphan.rs", "mod a;"),
	]);
	assert_eq!(
		walked("src/lib.rs", &tree),
		[
			"src/a.rs",
			"src/a/c.rs",
			"src/a/inline/d.rs",
			"src/b/e.rs",
			"src/b/mod.rs",
			"src/lib.rs"
		]
	);
}

#[test]
fn path_attribute_leads_from_the_folder_of_the_file() {
	let tree = sample(&[
		(
			"src/lib.rs",
			"#[path = \"../shared/x.inc\"] mod x; mod a; #[path = \"far\"] mod f { mod g; }",
		),
		("shared/x.inc", "mod y;"),
		("shared/y.rs", ""),
		(
			"src/a.rs",
			"#[path = \"side.rs\"] mod s; mod i { #[path = \"t.rs\"] mod t; }",
		),
		("src/side.rs", "mod near;"),
		("src/near.rs", ""),
		("src/a/i/t.rs", ""),
		("src/far/g.rs", ""),
	]);
	assert_eq!(
		walked("src/lib.rs", &tree),
		[
			"shared/x.inc",
			"shared/y.rs",
			"src/a.rs",
			"src/a/i/t.rs",
			"src/far/g.rs",
			"src/lib.rs",
			"src/near.rs",
			"src/side.rs"
		]
	);
}

#[test]
fn conditional_path_counts_beside_the_default_one() {
	let tree = sample(&[
		("lib.rs", "#[cfg_attr(unix, path = \"unix.rs\")] mod a;"),
		("unix.rs", ""),
		("a.rs", ""),
	]);
	assert_eq!(walked("lib.rs", &tree), ["a.rs", "lib.rs", "unix.rs"]);
}

#[test]
fn root_with_a_folder_of_its_name_looks_there_first() {
	let tree = sample(&[
		("tests/all.rs", "mod a; mod b;"),
		("tests/a.rs", ""),
		("tests/b.rs", ""),
		("tests/all/a.rs", ""),
	]);
	assert_eq!(
		walked("tests/all.rs", &tree),
		["tests/all.rs", "tests/all/a.rs", "tests/b.rs"]
	);
}

#[test]
fn skipped_file_is_left_out_with_its_modules_but_not_those_of_a_root() {
	let tree = sample(&[
		("lib.rs", "#![rustfmt::skip] mod a; mod b;"),
		("a.rs", "#![rustfmt::skip] mod c;"),
		("a/c.rs", ""),
		("b.rs", ""),
	]);
	assert_eq!(walked("lib.rs", &tree), ["b.rs"]);
}

#[test]
fn circle_of_files_and_links_ends() {
	let circle = sample(&[
		("lib.rs", "mod a;"),
		("a.rs", "#[path = \"lib.rs\"] mod l;"),
	]);
	assert_eq!(walked("lib.rs", &circle), ["a.rs", "lib.rs"]);
	let mut linked = sample(&[("s/lib.rs", "#[path = \"self/lib.rs\"] mod l;")]);
	linked.link = Some((PathBuf::from("s/self"), PathBuf::from("s")));
	assert_eq!(walked("s/lib.rs", &linked), ["s/lib.rs"]);
}

#[test]
fn file_behind_a_linked_folder_has_its_real_name() {
	let mut tree = sample(&[
		("src/lib.rs", "mod a; #[path = \"a/../out.rs\"] mod out;"),
		("shared/inner/mod.rs", "mod b;"),
		("shared/inner/b.rs", ""),
		("shared/out.rs", ""),
		("src/out.rs", ""),
	]);
	tree.link = Some((PathBuf::from("src/a"), PathBuf::from("shared/inner")));
	assert_eq!(
		walked("src/lib.rs", &tree),
		[
			"shared/inner/b.rs",
			"shared/inner/mod.rs",
			"shared/out.rs",
			"src/lib.rs"
		]
	);
}

#[test]
fn linked_root_has_its_modules_beside_the_real_file() {
	let mut tree = sample(&[
		("shared/x.rs", "mod y; mod z;"),
		("shared/y.rs", ""),
		("shared/x/z.rs", ""),
		("tests/y.rs", ""),
	]);
	tree.link = Some((PathBuf::from("tests/w.rs"), PathBuf::from("shared/x.rs")));
	assert_eq!(
		walked("tests/w.rs", &tree),
		["shared/x.rs", "shared/x/z.rs", "shared/y.rs"]
	);
}

#[test]
fn ignored_file_is_walked_through_and_not_named() {
	let mut tree = sample(&[
		("src/lib.rs", "mod gen; mod b; #[path = \"far.inc\"] mod f;"),
		("src/tracked.rs", "mod inner;"),
		("src/inner.rs", ""),
		("src/b.rs", ""),
		("src/g.rs", ""),
	]);
	tree.ignored_map = [
		("src/gen/mod.rs", "#[path = \"../tracked.rs\"] mod tracked;"),
		("src/b/mod.rs", "#[path = \"../lost.rs\"] mod lost;"),
		("src/far.inc", "mod g;"),
	]
	.map(|(path, text)| (PathBuf::from(path), text.to_owned()))
	.into();
	assert_eq!(
		walked("src/lib.rs", &tree),
		[
			"src/b.rs",
			"src/g.rs",
			"src/inner.rs",
			"src/lib.rs",
			"src/tracked.rs"
		]
	);
}
