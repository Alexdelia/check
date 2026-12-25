use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use once::Key;
use tree::{Entry, EntryKind, ObjectFormat, ObjectId, Tree};

use crate::TestRequest;
use crate::disk_input::DiskInput;
use crate::input_digest::{InputDigest, InputSource};
use crate::test_support::{Project, wait};
use crate::workspace::{Package, Workspace};

const FILE_LIST: [&str; 15] = [
	"README.md",
	"dx/config.toml",
	"dx/tool.rs",
	"one/Cargo.toml",
	"one/README.md",
	"one/build.rs",
	"one/data/build.rs",
	"one/inner/data.txt",
	"one/inner/src/lib.rs",
	"one/src/a.snap",
	"one/src/lib.rs",
	"one/tests/run.rs",
	"one/tests/ui/pass.rs",
	"two/data.txt",
	"two/src/lib.rs",
];

const PLAIN: Layout<'_> = Layout {
	compiled_list: &[],
	package_list: &[("one", "one"), ("two", "one"), ("three", "two")],
};

struct Layout<'layout> {
	compiled_list: &'layout [&'layout str],
	package_list: &'layout [(&'layout str, &'layout str)],
}

fn workspace(root: &Path, layout: &Layout<'_>) -> Workspace {
	Workspace {
		package_list: layout
			.package_list
			.iter()
			.map(|(name, dependency)| Package {
				dependency_list: vec![root.join(dependency)],
				directory: root.join(name).components().collect(),
				id: (*name).to_owned(),
				name: (*name).to_owned(),
			})
			.collect(),
		..Workspace::default()
	}
}

fn key_list(file_list: &[(&str, &str, EntryKind)], layout: &Layout<'_>) -> Vec<Key> {
	let project = Project::new();
	let entry_list = file_list
		.iter()
		.map(|(name, content, kind)| {
			project.write(name, content);
			let id = ObjectId::of_blob(ObjectFormat::Sha1, b"same in the tree");
			(PathBuf::from(name), Entry { id, kind: *kind })
		})
		.collect();
	let tree = Tree::from_entry_list(entry_list);
	project.with_request(|request| {
		let with_tree = TestRequest {
			tree: &tree,
			..*request
		};
		let workspace = workspace(request.root, layout);
		let compiled_set: BTreeSet<PathBuf> = layout
			.compiled_list
			.iter()
			.map(|name| request.root.join(name))
			.collect();
		let digest = InputDigest::read(&InputSource {
			compiled_set: &compiled_set,
			disk: &wait(DiskInput::read(&with_tree, &project.memory)),
			request: &with_tree,
			root: request.root,
			workspace: &workspace,
		});
		workspace
			.package_list
			.iter()
			.map(|package| digest.key(&workspace, package))
			.collect()
	})
}

fn changed_by<'layout>(name: &str, layout: &Layout<'layout>) -> Vec<&'layout str> {
	let mut file_list: Vec<(&str, &str, EntryKind)> = FILE_LIST
		.iter()
		.map(|file| (*file, "before", EntryKind::File))
		.collect();
	let before = key_list(&file_list, layout);
	file_list.retain(|file| file.0 != name);
	file_list.push((name, "after", EntryKind::File));
	let after = key_list(&file_list, layout);
	layout
		.package_list
		.iter()
		.zip(before.iter().zip(&after))
		.filter(|named| named.1.0 != named.1.1)
		.map(|named| named.0.0)
		.collect()
}

fn assert_reach(layout: &Layout<'_>, case_list: &[(&str, &[&str])]) {
	for (name, expected) in case_list {
		assert_eq!(changed_by(name, layout), *expected, "{name}");
	}
}

#[test]
fn change_reaches_the_packages_that_may_read_the_file() {
	assert_reach(
		&PLAIN,
		&[
			("README.md", &["one", "two", "three"]),
			("dx/config.toml", &["one", "two", "three"]),
			("dx/tool.rs", &["one", "two", "three"]),
			("new.json", &["one", "two", "three"]),
			("one/Cargo.toml", &["one", "two", "three"]),
			("one/README.md", &["one", "two", "three"]),
			("one/build.rs", &["one"]),
			("one/data/build.rs", &["one"]),
			("one/src/a.snap", &["one", "two", "three"]),
			("one/src/lib.rs", &["one"]),
			("one/tests/run.rs", &["one"]),
			("two/data.txt", &["two", "three"]),
			("two/src/lib.rs", &["two"]),
		],
	);
}

#[test]
fn root_package_owns_the_rest_and_shares_it() {
	let layout = Layout {
		compiled_list: &[],
		package_list: &[("one", "one"), ("two", "one"), ("three", "two"), ("", "")],
	};
	assert_reach(
		&layout,
		&[
			("dx/config.toml", &["one", "two", "three", ""]),
			("one/data/build.rs", &["one"]),
			("src/lib.rs", &[""]),
			("two/data.txt", &["two", "three"]),
		],
	);
}

#[test]
fn package_reads_what_a_package_inside_of_it_holds() {
	let layout = Layout {
		compiled_list: &["one/inner/src/lib.rs"],
		package_list: &[("one", "one"), ("one/inner", "one/inner"), ("two", "one")],
	};
	assert_reach(
		&layout,
		&[
			("one/inner/data.txt", &["one", "one/inner", "two"]),
			("one/inner/src/lib.rs", &["one/inner"]),
			("one/data/build.rs", &["one"]),
		],
	);
}

#[test]
fn source_that_no_unit_compiled_is_data() {
	let layout = Layout {
		compiled_list: &["one/src/lib.rs", "one/tests/run.rs"],
		..PLAIN
	};
	assert_reach(
		&layout,
		&[
			("one/src/lib.rs", &["one"]),
			("one/src/template.rs", &["one", "two", "three"]),
			("one/tests/run.rs", &["one"]),
			("one/tests/ui/pass.rs", &["one", "two", "three"]),
			("two/src/template.rs", &["two"]),
		],
	);
}

#[test]
fn kind_name_and_presence_of_a_file_count() {
	let named = |name: &str, kind| key_list(&[(name, "x", kind)], &PLAIN);
	let plain = named("one/a", EntryKind::File);
	assert_ne!(plain, named("one/b", EntryKind::File));
	assert_ne!(plain, named("one/a", EntryKind::Executable));
	assert_ne!(
		named("one/a", EntryKind::Symlink),
		named("one/a", EntryKind::Submodule)
	);
	assert_ne!(plain, key_list(&[], &PLAIN));
}
