use std::path::{Path, PathBuf};

use crate::reached_module;
use crate::test_support::module_sample::{Sample, sample, shown_set, walked};

fn refusing_list(root: &str, tree: &Sample) -> Vec<String> {
	shown_set(&reached_module([Path::new(root)], tree).refusing_set)
}

fn walked_together<const COUNT: usize>(root_list: [&str; COUNT], tree: &Sample) -> Vec<String> {
	shown_set(&reached_module(root_list.map(Path::new), tree).path_set)
}

#[test]
fn module_shared_by_many_roots_is_entered_once() {
	let tree = sample(&[
		(
			"tests/a.rs",
			"mod common; mod x; #[path = \"x.rs\"] mod again;",
		),
		("tests/b.rs", "mod common;"),
		("tests/c.rs", "mod common;"),
		("tests/common/mod.rs", "mod y;"),
		("tests/common/y.rs", ""),
		("tests/x.rs", ""),
	]);
	let found = walked_together(["tests/a.rs", "tests/b.rs", "tests/c.rs"], &tree);
	assert_eq!(found.len(), 6);
	assert_eq!(tree.asked_list.borrow().len(), 6);
}

#[test]
fn skipped_root_that_is_a_module_too_keeps_its_modules() {
	let tree = sample(&[
		("lib.rs", "#[path = \"main.rs\"] mod m;"),
		("main.rs", "#![rustfmt::skip] mod a;"),
		("a.rs", ""),
	]);
	assert_eq!(
		walked_together(["lib.rs", "main.rs"], &tree),
		["a.rs", "lib.rs"]
	);
}

#[test]
fn first_way_to_a_file_wins_in_1_root() {
	let mut tree = sample(&[
		("lib.rs", "mod a; #[path = \"a.rs\"] mod b;"),
		("a.rs", "mod c;"),
		("a/c.rs", ""),
		("c.rs", ""),
		("main.rs", "#[path = \"a.rs\"] mod b;"),
	]);
	assert_eq!(walked("lib.rs", &tree), ["a.rs", "a/c.rs", "lib.rs"]);
	assert_eq!(walked("main.rs", &tree), ["a.rs", "c.rs", "main.rs"]);
	let root_list = ["lib.rs", "main.rs"];
	assert_eq!(walked_together(root_list, &tree).len(), 5);
	drop(tree.file_map.remove(Path::new("lib.rs")));
	assert_eq!(walked_together(root_list, &tree).len(), 3);
}

#[test]
fn first_way_counts_behind_a_file_another_root_entered() {
	let tree = sample(&[
		("src/lib.rs", "mod a;"),
		("src/a.rs", "#[path = \"b.rs\"] mod b;"),
		("src/b.rs", "mod c;"),
		("src/b/c.rs", ""),
		("src/c.rs", ""),
		("src/main.rs", "mod a; mod b;"),
	]);
	let expected = [
		"src/a.rs",
		"src/b.rs",
		"src/c.rs",
		"src/lib.rs",
		"src/main.rs",
	];
	for root_list in [["src/lib.rs", "src/main.rs"], ["src/main.rs", "src/lib.rs"]] {
		assert_eq!(walked_together(root_list, &tree), expected);
	}
}

#[test]
fn file_whose_module_has_no_file_or_2_is_told() {
	let mut tree = sample(&[
		("src/lib.rs", "mod a; mod i { mod gone; }"),
		("src/a.rs", "mod gone;"),
		("src/unused.rs", "mod gone;"),
		("src/main.rs", "#[path = \"gone.rs\"] mod b;"),
		(
			"src/good.rs",
			"mod gen; #[cfg_attr(x, path = \"a/no.rs\")] mod gen; #[cfg_attr(x, path = \"side.rs\")] mod no; #[cfg_attr(x, path = \"side.rs\")] mod side; #[rustfmt::skip] mod gone; #[path = \"../../out.rs\"] mod out;",
		),
		("src/side.rs", ""),
		("src/bad.rs", "#[cfg_attr(x, path = \"gone.rs\")] mod no;"),
		("src/two.rs", "mod side;"),
		("src/side/mod.rs", ""),
		("src/far.rs", "#[path = \"../../gone.rs\"] mod out;"),
	]);
	tree.ignored_map = ["src/gen/mod.rs", "src/../../out.rs"]
		.map(|path| (PathBuf::from(path), String::new()))
		.into();
	assert_eq!(
		refusing_list("src/lib.rs", &tree),
		["src/a.rs", "src/lib.rs"]
	);
	for path in ["src/main.rs", "src/bad.rs", "src/far.rs", "src/two.rs"] {
		assert_eq!(refusing_list(path, &tree), [path]);
	}
	assert_eq!(refusing_list("src/good.rs", &tree), Vec::<String>::new());
}

#[test]
fn module_of_a_way_not_taken_refuses_nothing() {
	let tree = sample(&[
		("lib.rs", "#[path = \"a.rs\"] mod b; mod a;"),
		("a.rs", "mod c;"),
		("c.rs", ""),
	]);
	assert_eq!(refusing_list("lib.rs", &tree), Vec::<String>::new());
}
