use std::path::{Path, PathBuf};

use once::Key;
use tree::{Entry, EntryKind, ObjectFormat, ObjectId, Tree};

use crate::TestRequest;
use crate::input_digest::InputDigest;
use crate::test_support::Project;
use crate::workspace::{Package, Workspace};

const FILE_LIST: [&str; 11] = [
	"README.md",
	"dx/config.toml",
	"dx/tool.rs",
	"one/Cargo.toml",
	"one/build.rs",
	"one/data/build.rs",
	"one/src/a.snap",
	"one/src/lib.rs",
	"one/tests/run.rs",
	"two/data.txt",
	"two/src/lib.rs",
];

fn entry(content: &str) -> Entry {
	Entry {
		id: ObjectId::of_blob(ObjectFormat::Sha1, content.as_bytes()),
		kind: EntryKind::File,
	}
}

fn workspace(root: &Path, root_package: bool) -> Workspace {
	let package = |name: &str, dependency: &str| Package {
		dependency_list: vec![root.join(dependency)],
		directory: root.join(name),
		id: name.to_owned(),
		name: name.to_owned(),
	};
	let mut package_list = vec![
		package("one", "one"),
		package("two", "one"),
		package("three", "two"),
	];
	if root_package {
		package_list.push(Package {
			dependency_list: Vec::new(),
			directory: root.to_path_buf(),
			id: "root".to_owned(),
			name: "root".to_owned(),
		});
	}
	Workspace {
		package_list,
		..Workspace::default()
	}
}

fn key_list(file_list: &[(PathBuf, Entry)], root_package: bool) -> Vec<Key> {
	let project = Project::new();
	let tree = Tree::from_entry_list(file_list.to_vec());
	project.with_request(|request| {
		let with_tree = TestRequest {
			tree: &tree,
			..*request
		};
		let workspace = workspace(request.root, root_package);
		let digest = InputDigest::read(&with_tree, &workspace);
		workspace
			.package_list
			.iter()
			.map(|package| digest.key(&workspace, package))
			.collect()
	})
}

fn changed_by(name: &str, root_package: bool) -> Vec<&'static str> {
	let mut file_list: Vec<(PathBuf, Entry)> = FILE_LIST
		.iter()
		.map(|file| (PathBuf::from(file), entry("before")))
		.collect();
	let before = key_list(&file_list, root_package);
	file_list.retain(|file| file.0 != Path::new(name));
	file_list.push((PathBuf::from(name), entry("after")));
	let after = key_list(&file_list, root_package);
	["one", "two", "three", "root"]
		.into_iter()
		.zip(before.iter().zip(&after))
		.filter(|named| named.1.0 != named.1.1)
		.map(|named| named.0)
		.collect()
}

#[test]
fn change_reaches_the_packages_that_may_read_the_file() {
	let case_list: [(&str, &[&str]); 12] = [
		("README.md", &[]),
		("dx/config.toml", &["one", "two", "three"]),
		("dx/tool.rs", &["one", "two", "three"]),
		("new.json", &["one", "two", "three"]),
		("one/Cargo.toml", &["one", "two", "three"]),
		("one/build.rs", &[]),
		("one/data/build.rs", &["one"]),
		("one/src/a.snap", &["one", "two", "three"]),
		("one/src/lib.rs", &[]),
		("one/tests/run.rs", &["one"]),
		("two/data.txt", &["two", "three"]),
		("two/src/lib.rs", &[]),
	];
	for (name, expected) in case_list {
		assert_eq!(changed_by(name, false), expected, "{name}");
	}
}

#[test]
fn root_package_owns_the_rest_and_shares_it() {
	let case_list: [(&str, &[&str]); 4] = [
		("dx/config.toml", &["one", "two", "three", "root"]),
		("one/data/build.rs", &["one"]),
		("src/lib.rs", &[]),
		("two/data.txt", &["two", "three"]),
	];
	for (name, expected) in case_list {
		assert_eq!(changed_by(name, true), expected, "{name}");
	}
}

#[test]
fn kind_and_name_of_a_file_count() {
	let named = |name: &str, kind| {
		key_list(
			&[(PathBuf::from(name), Entry { kind, ..entry("x") })],
			false,
		)
	};
	let plain = named("one/a", EntryKind::File);
	assert_ne!(plain, named("one/b", EntryKind::File));
	assert_ne!(plain, named("one/a", EntryKind::Executable));
	assert_ne!(
		named("one/a", EntryKind::Symlink),
		named("one/a", EntryKind::Submodule)
	);
}
