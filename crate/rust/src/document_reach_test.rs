use std::collections::BTreeSet;
use std::fs;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};

use once::{Key, KeyEncoder};
use tree::{Entry, EntryKind, ObjectFormat, ObjectId, Tree};

use crate::TestRequest;
use crate::disk_input::DiskInput;
use crate::document_reach::DocumentReach;
use crate::input_digest::InputSource;
use crate::test_support::Project;
use crate::workspace::{Package, Workspace};

const DOCUMENT_LIST: [&str; 2] = ["README.md", "doc/a.md"];
const PLAIN: &str = "pub fn plain() {}";

fn key_of(name: &str) -> Key {
	let mut encoder = KeyEncoder::new("document", 1);
	encoder.push_text(name);
	encoder.key()
}

fn package(folder: &Path, name: &str, dependency_list: &[&str]) -> Package {
	Package {
		dependency_list: dependency_list
			.iter()
			.map(|used| folder.join(used))
			.collect(),
		directory: folder.join(name),
		has_outside_target: false,
		id: name.to_owned(),
		name: name.to_owned(),
	}
}

fn read_list(own: &str, dependency: &str) -> Vec<&'static str> {
	read_in(&Project::new(), own, dependency)
}

fn read_in(project: &Project, own: &str, dependency: &str) -> Vec<&'static str> {
	read_with(project, None, own, dependency)
}

fn read_with(
	project: &Project,
	tree: Option<&Tree>,
	own: &str,
	dependency: &str,
) -> Vec<&'static str> {
	for document in DOCUMENT_LIST {
		project.write(document, "x");
	}
	project.write("crate/other/src/lib.rs", PLAIN);
	project.write("crate/own/src/lib.rs", own);
	project.write("crate/dependency/src/lib.rs", dependency);
	project.with_request(|plain| {
		let request = &TestRequest {
			tree: tree.unwrap_or(plain.tree),
			..*plain
		};
		let crate_folder = request.root.join("crate");
		let package =
			|name: &str, dependency_list: &[&str]| package(&crate_folder, name, dependency_list);
		let workspace = Workspace {
			package_list: vec![package("own", &["dependency"]), package("dependency", &[])],
			root: request.root.to_path_buf(),
			..Workspace::default()
		};
		let compiled_set: BTreeSet<PathBuf> = ["own", "dependency"]
			.iter()
			.map(|name| request.root.join(format!("crate/{name}/src/lib.rs")))
			.collect();
		let reach = DocumentReach::read(
			&InputSource {
				compiled_set: &compiled_set,
				disk: &DiskInput::default(),
				request,
				root: request.root,
				workspace: &workspace,
			},
			DOCUMENT_LIST
				.map(|name| (PathBuf::from(name), key_of(name)))
				.to_vec(),
		);
		let reader = &workspace.package_list[0];
		let found: Vec<_> = reach
			.key_list(reader, &workspace.dependency_closure(reader))
			.copied()
			.collect();
		DOCUMENT_LIST
			.into_iter()
			.filter(|name| found.contains(&key_of(name)))
			.collect()
	})
}

#[test]
fn code_that_stays_in_its_package_reads_no_document_outside_of_it() {
	for own in [
		PLAIN,
		"fs::read_dir(env!(\"CARGO_MANIFEST_DIR\"))",
		"fs::read_to_string(folder.path().join(name)); format!(\"{name}.txt\")",
		"for letter in 'a'..'z' {} // see ../..",
		"fs::read_dir(\"data\")",
	] {
		assert_eq!(read_list(own, PLAIN), [""; 0], "{own}");
		assert_eq!(read_list(PLAIN, own), [""; 0], "{own}");
	}
}

#[test]
fn document_that_the_code_names_is_read() {
	for named in ["root().join(\"README.md\")", "include_str!(\"README.md\")"] {
		assert_eq!(read_list(named, PLAIN), ["README.md"], "{named}");
		assert_eq!(read_list(PLAIN, named), ["README.md"], "{named}");
	}
}

#[test]
fn code_that_shows_a_way_out_may_read_every_document() {
	for own in [
		"Path::new(env!(\"CARGO_MANIFEST_DIR\")).join(\"../..\")",
		"concat!(env!(\"CARGO_MANIFEST_DIR\"), \"/../../doc\")",
		"include_str!(\"../../../README.md\")",
		"Path::new(env!(\"CARGO_MANIFEST_DIR\")).parent()",
		"Path::new(env!(\"CARGO_MANIFEST_DIR\")).with_file_name(\"doc\")",
		"Path::new(\"..\").join(\"..\")",
		"format!(\"../../doc/{name}.md\")",
		"Command::new(\"git\").args([\"rev-parse\", \"--show-toplevel\"])",
		"Command::new(\"sh\").arg(\"-c\")",
		"env::var(\"CARGO_WORKSPACE_DIR\"); fs::read(workspace_root)",
		"env::current_dir().ancestors()",
		"fs::read_dir(folder)",
		"fs::read_dir(\"/proc\")",
		"env::var(\"PWD\")",
	] {
		assert_eq!(read_list(own, PLAIN), DOCUMENT_LIST, "{own}");
		assert_eq!(read_list(PLAIN, own), DOCUMENT_LIST, "{own}");
	}
}

#[test]
fn variable_that_a_cargo_config_sets_is_a_way_out() {
	let project = Project::new();
	let own = "fs::read_to_string(env!(\"GUIDE\"))";
	assert_eq!(read_in(&project, own, PLAIN), [""; 0]);
	project.write(".cargo/config.toml", "[env]\nGUIDE = \"doc/a.md\"\n");
	assert_eq!(read_in(&project, own, PLAIN), DOCUMENT_LIST);
}

#[test]
fn data_that_climbs_leads_out_only_code_that_opens_files() {
	let project = Project::new();
	project.write("crate/own/list.txt", "../../doc/a.md\n");
	assert_eq!(read_in(&project, PLAIN, PLAIN), [""; 0]);
	assert_eq!(
		read_in(&project, "fs::read_to_string(\"list.txt\")", PLAIN),
		DOCUMENT_LIST
	);
}

#[test]
fn link_out_of_the_package_names_what_is_behind_it() {
	let project = Project::new();
	project.write("doc/a.md", "x");
	fs::create_dir_all(project.path("crate/own")).unwrap();
	symlink("../../doc", project.path("crate/own/page")).unwrap();
	let tree = Tree::from_entry_list(vec![(
		PathBuf::from("crate/own/page"),
		Entry {
			id: ObjectId::of_blob(ObjectFormat::Sha1, b"../../doc"),
			kind: EntryKind::Symlink,
		},
	)]);
	assert_eq!(read_with(&project, Some(&tree), PLAIN, PLAIN), ["doc/a.md"]);
}
