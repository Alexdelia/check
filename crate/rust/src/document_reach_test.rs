use std::collections::BTreeSet;
use std::path::PathBuf;

use once::{Key, KeyEncoder};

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

fn read_list(own: &str, dependency: &str) -> Vec<&'static str> {
	let project = Project::new();
	for document in DOCUMENT_LIST {
		project.write(document, "x");
	}
	project.write("crate/other/src/lib.rs", PLAIN);
	project.write("crate/own/src/lib.rs", own);
	project.write("crate/dependency/src/lib.rs", dependency);
	project.with_request(|request| {
		let crate_folder = request.root.join("crate");
		let package = |name: &str, dependency_list: &[&str]| Package {
			dependency_list: dependency_list
				.iter()
				.map(|used| crate_folder.join(used))
				.collect(),
			directory: crate_folder.join(name),
			id: name.to_owned(),
			name: name.to_owned(),
		};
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
		"fs::read_dir(folder.path()); format!(\"{name}.txt\")",
		"Key::parse(\"../x\"); fs::read_dir(\"/proc\")",
		"for letter in 'a'..'z' {} // see ../..",
		"include!(\"../src/part.rs\")",
	] {
		assert_eq!(read_list(own, PLAIN), [""; 0], "{own}");
		assert_eq!(read_list(PLAIN, own), [""; 0], "{own}");
	}
	assert_eq!(read_list(PLAIN, "fs::read_dir(x); x.ancestors()"), [""; 0]);
}

#[test]
fn document_that_the_code_names_is_read() {
	for named in [
		"include_str!(\"../../../README.md\")",
		"root().join(\"README.md\")",
	] {
		assert_eq!(read_list(named, PLAIN), ["README.md"], "{named}");
		assert_eq!(read_list(PLAIN, named), ["README.md"], "{named}");
	}
}

#[test]
fn code_that_leaves_its_package_may_read_every_document() {
	for own in [
		"Path::new(env!(\"CARGO_MANIFEST_DIR\")).join(\"../..\")",
		"concat!(env!(\"CARGO_MANIFEST_DIR\"), \"/../../doc\")",
		"Path::new(env!(\"CARGO_MANIFEST_DIR\")).parent()",
		"Path::new(\"..\").join(\"..\")",
		"format!(\"../../doc/{name}.md\")",
		"Command::new(\"git\").args([\"rev-parse\", \"--show-toplevel\"])",
		"env::var(\"CARGO_WORKSPACE_DIR\")",
	] {
		assert_eq!(read_list(own, PLAIN), DOCUMENT_LIST, "{own}");
		assert_eq!(read_list(PLAIN, own), DOCUMENT_LIST, "{own}");
	}
	assert_eq!(
		read_list("env::current_dir().ancestors(); fs::read_dir(x)", PLAIN),
		DOCUMENT_LIST
	);
}
