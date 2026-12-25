use std::fs;
use std::path::{Path, PathBuf};

use tempfile::TempDir;

use crate::cargo_message::{Artifact, CargoLog, ScriptRun};
use crate::compiled_source::compiled_source_set;
use crate::workspace::{Package, Workspace};

fn write(root: &Path, name: &str, content: &str) {
	let path = root.join(name);
	fs::create_dir_all(path.parent().unwrap()).unwrap();
	fs::write(path, content).unwrap();
}

fn compiled_list(root: &Path, log: &CargoLog) -> Vec<PathBuf> {
	let workspace = Workspace {
		package_list: vec![Package {
			directory: root.join("one"),
			has_outside_target: false,
			id: "one-id".to_owned(),
			name: "one".to_owned(),
			..Package::default()
		}],
		root: root.to_path_buf(),
		..Workspace::default()
	};
	compiled_source_set(log, &workspace, &root.join("target"))
		.into_iter()
		.map(|path| path.strip_prefix(root).unwrap().to_path_buf())
		.collect()
}

fn artifact(root: &Path, package: &str) -> Artifact {
	Artifact {
		file_list: vec![root.join("target/debug/build/one/1/out/libone.rlib")],
		package: package.to_owned(),
		source: root.join("one/src/lib.rs"),
		..Artifact::default()
	}
}

#[test]
fn sources_of_a_unit_are_its_root_and_what_its_dependency_file_names() {
	let folder = TempDir::new().unwrap();
	let root = folder.path();
	write(root, "target/debug/build/one/1/out/libone.rlib", "x");
	let content = format!(
		"one/src/../data.txt:\n./one/src/part.rs:\n{root}/target/debug/build/one/2/out/made.rs:\n",
		root = root.display()
	);
	write(root, "target/debug/build/one/1/out/one.d", &content);
	let log = CargoLog {
		artifact_list: vec![artifact(root, "one-id")],
		..CargoLog::default()
	};
	assert_eq!(
		compiled_list(root, &log),
		["one/data.txt", "one/src/lib.rs", "one/src/part.rs"].map(PathBuf::from)
	);
}

#[test]
fn package_from_a_registry_is_left_out() {
	let folder = TempDir::new().unwrap();
	let log = CargoLog {
		artifact_list: vec![artifact(folder.path(), "far-id")],
		script_list: vec![ScriptRun {
			output_folder: folder.path().join("target/debug/build/far/1/out"),
			package: "far-id".to_owned(),
		}],
	};
	assert_eq!(compiled_list(folder.path(), &log), Vec::<PathBuf>::new());
}

#[test]
fn files_a_build_script_watches_count_and_folders_and_git_do_not() {
	for instruction_file in ["1/run/stdout", "1/output"] {
		let folder = TempDir::new().unwrap();
		let root = folder.path();
		for name in [".git/HEAD", "one/a.txt", "one/folder/b.txt", "shared.txt"] {
			write(root, name, "x");
		}
		write(
			root,
			&format!("target/debug/build/one/{instruction_file}"),
			"cargo:rerun-if-changed=a.txt\ncargo::rerun-if-changed=../shared.txt\ncargo::rerun-if-changed=../.git/HEAD\ncargo::rerun-if-changed=folder\ncargo::rerun-if-changed=gone\ncargo::rustc-cfg=a\n",
		);
		let log = CargoLog {
			script_list: vec![ScriptRun {
				output_folder: root.join("target/debug/build/one/1/out"),
				package: "one-id".to_owned(),
			}],
			..CargoLog::default()
		};
		assert_eq!(
			compiled_list(root, &log),
			["one/a.txt", "shared.txt"].map(PathBuf::from),
			"{instruction_file}"
		);
	}
}
