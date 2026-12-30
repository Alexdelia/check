use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;

use crate::{ModuleOutline, SourceTree, module_file_set};

#[derive(Default)]
struct Sample {
	asked_list: RefCell<Vec<PathBuf>>,
	file_map: BTreeMap<PathBuf, String>,
	ignored_map: BTreeMap<PathBuf, String>,
	link: Option<(PathBuf, PathBuf)>,
}

impl SourceTree for Sample {
	fn holds_file(&self, path: &Path) -> bool {
		self.file_map.contains_key(&self.real_path(path))
	}

	fn holds_folder(&self, path: &Path) -> bool {
		let real = self.real_path(path);
		self.file_map
			.keys()
			.any(|file| *file != real && file.starts_with(&real))
	}

	fn holds_ignored_file(&self, path: &Path) -> bool {
		self.ignored_map.contains_key(&self.real_path(path))
	}

	fn outline(&self, path: &Path) -> Option<Rc<ModuleOutline>> {
		self.asked_list.borrow_mut().push(path.to_path_buf());
		self.file_map
			.get(path)
			.or_else(|| self.ignored_map.get(path))
			.map(|text| Rc::new(ModuleOutline::of(text)))
	}

	fn real_path(&self, path: &Path) -> PathBuf {
		let mut real = path.to_path_buf();
		if let Some((link, target)) = &self.link {
			while let Ok(rest) = real.strip_prefix(link) {
				real = if rest.as_os_str().is_empty() {
					target.clone()
				} else {
					target.join(rest)
				};
				if target.starts_with(link) {
					break;
				}
			}
		}
		real
	}
}

fn sample(file_list: &[(&str, &str)]) -> Sample {
	Sample {
		file_map: file_list
			.iter()
			.map(|(path, text)| (PathBuf::from(path), (*text).to_owned()))
			.collect(),
		..Sample::default()
	}
}

fn walked(root: &str, tree: &Sample) -> Vec<String> {
	let mut path_list: Vec<String> = module_file_set([Path::new(root)], tree)
		.into_iter()
		.map(|path| path.to_str().unwrap().to_owned())
		.collect();
	path_list.sort();
	path_list
}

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

#[test]
fn module_shared_by_many_roots_is_entered_once() {
	let tree = sample(&[
		("tests/a.rs", "mod common;"),
		("tests/b.rs", "mod common;"),
		("tests/common/mod.rs", "mod x;"),
		("tests/common/x.rs", ""),
	]);
	let root_list = ["tests/a.rs", "tests/b.rs"].map(Path::new);
	assert_eq!(module_file_set(root_list, &tree).len(), 4);
	assert_eq!(tree.asked_list.borrow().len(), 4);
}

#[test]
fn skipped_root_that_is_a_module_too_keeps_its_modules() {
	let tree = sample(&[
		("lib.rs", "#[path = \"main.rs\"] mod m;"),
		("main.rs", "#![rustfmt::skip] mod a;"),
		("a.rs", ""),
	]);
	let root_list = ["lib.rs", "main.rs"].map(Path::new);
	let expected = BTreeSet::from(["a.rs", "lib.rs"].map(PathBuf::from));
	assert_eq!(module_file_set(root_list, &tree), expected);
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
	let root_list = ["lib.rs", "main.rs"].map(Path::new);
	assert_eq!(module_file_set(root_list, &tree).len(), 5);
	drop(tree.file_map.remove(Path::new("lib.rs")));
	assert_eq!(module_file_set(root_list, &tree).len(), 3);
}
