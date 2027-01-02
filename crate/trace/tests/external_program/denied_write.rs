use std::fs;
use std::path::{Path, PathBuf};

use trace::{Journal, WriteGuard};

use crate::program::program_on_path;
use crate::project::Project;

const WRITE_LIST: [(&str, &str); 12] = [
	("echo 2 > guarded/file", "guarded/file"),
	("echo 2 >> link/file", "guarded/file"),
	("echo 2 > file_link", "guarded/file"),
	("echo 2 > link/new", "guarded/new"),
	("echo 2 > dangling", "guarded/dangling"),
	("mkdir link/folder", "guarded/folder"),
	("rm link/file", "guarded/file"),
	("rmdir link/empty", "guarded/empty"),
	("mv own link/own", "guarded/own"),
	("mv link/file moved", "guarded/file"),
	("ln -s own link/soft", "guarded/soft"),
	("chmod +x link/file", "guarded/file"),
];

fn project() -> Project {
	let project = Project::with_supervisor();
	for folder in ["guarded/__pycache__", "guarded/empty", "guarded/free"] {
		fs::create_dir_all(project.path(folder)).unwrap();
	}
	for file in ["guarded/file", "own"] {
		fs::write(project.path(file), "1").unwrap();
	}
	project.link("guarded", "link");
	project.link("guarded/file", "file_link");
	project.link("guarded/dangling", "dangling");
	project
}

fn denied(project: &Project, script: &str) -> (String, Option<PathBuf>) {
	let guard = WriteGuard::new(&[project.path("guarded")], &[project.path("guarded/free")]);
	let mut denied = None;
	let (captured, _) = project.watched_as(
		|supervisor, _| {
			let journal = Journal::guarded_by(guard);
			let supervised = supervisor.expect(&journal);
			denied = Some(journal);
			supervised
		},
		&program_on_path("bash"),
		&["-c", script],
	);
	let text = String::from_utf8(captured.stderr).unwrap();
	(text, denied.unwrap().denied_path())
}

fn name_list(folder: &Path) -> Vec<String> {
	let mut name_list: Vec<String> = fs::read_dir(folder)
		.unwrap()
		.map(|entry| entry.unwrap().file_name().into_string().unwrap())
		.collect();
	name_list.sort();
	name_list
}

#[test]
fn guarded_folder_is_a_read_only_file_system() {
	let project = project();
	for (script, expected) in WRITE_LIST {
		let (text, path) = denied(&project, script);
		assert!(text.contains("Read-only file system"), "{script}: {text}");
		assert_eq!(path, Some(project.path(expected)), "{script}");
	}
	assert_eq!(fs::read(project.path("guarded/file")).unwrap(), b"1");
	assert_eq!(
		name_list(&project.path("guarded")),
		["__pycache__", "empty", "file", "free"]
	);
	assert!(project.path("own").exists());
}

#[test]
fn what_is_read_compiled_free_or_outside_is_not_denied() {
	let project = project();
	for script in [
		"cat link/file guarded/file",
		"echo 2 > link/__pycache__/a.pyc",
		"mv link/__pycache__/a.pyc link/__pycache__/b.pyc",
		"echo 2 > link/free/new",
		"echo 2 > own",
		"mkdir -p link/empty",
		"rm -f link/none",
	] {
		let (text, path) = denied(&project, script);
		assert!(!text.contains("Read-only"), "{script}: {text}");
		assert_eq!(path, None, "{script}");
	}
}
