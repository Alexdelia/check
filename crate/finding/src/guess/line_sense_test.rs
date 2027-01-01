use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use crate::test_support::guessed_in;
use crate::{GuessRequest, ProjectFile, ToolText, guess};

const PATH_LIST: &[&str] = &[
	"db/schema.sql",
	"mkdocs.yml",
	"pyproject.toml",
	"schema.yaml",
	"script/open.sh",
	"src/a.h",
	"src/a.rs",
	"src/b.rs",
	"src/c.rs",
	"src/main.c",
];
const NOTHING: &[&str] = &[];

fn read(text: &str) -> Vec<String> {
	guessed_in(PATH_LIST, text)
}

#[test]
fn harmless_path_is_no_place_of_an_error() {
	for text in [
		"test src/a.rs ... ok\ntest src/b.rs ... ok\nerror: linker cc not found\n",
		"reading src/a.rs\nloading src/b.rs\nTypeError: x is undefined\n",
		"Checking src/a.rs\nChecking src/b.rs\nChecking src/c.rs\nFound 3 problems\n",
		"ok src/a.rs:3 passed\nSegmentation fault (core dumped)\n",
		"INFO  opened src/a.rs:12\nTraceback: assertion failed: x == y\n",
		"src/a.rs    10    0   100%\nsrc/b.rs    12    0   100%\nFAIL Required coverage\n",
		"Using config file at pyproject.toml\nerror: no module found\n",
		"INFO    -  Config file: mkdocs.yml\nERROR   -  build failed\n",
		"+ psql --file db/schema.sql\n+ exit 3\n",
	] {
		assert_eq!(read(text), NOTHING, "{text}");
	}
}

#[test]
fn include_trail_is_no_finding() {
	assert_eq!(
		read(concat!(
			"In file included from src/main.c:1:\n",
			"src/a.h:2:5: error: unknown type name 'foo'\n",
		)),
		["error src/a.h:2:5 unknown type name 'foo' [-]"]
	);
}

#[test]
fn error_no_place_holds_is_shown_beside_the_places() {
	assert_eq!(
		read("src/a.rs:3: warning: odd thing here\nerror: cannot reach the database\n"),
		["warning src/a.rs:3 odd thing here [-]", "and the output"]
	);
	assert_eq!(
		read(
			"src/a.rs:3: error: odd thing here\nFound 1 error in 1 file\nmake: *** [lint] Error 1\n"
		),
		["error src/a.rs:3 odd thing here [-]"]
	);
}

#[test]
fn place_without_a_message_is_shown_beside_the_output() {
	assert_eq!(
		read("src/a.rs:3:4\n"),
		["error src/a.rs:3:4 reported [-]", "and the output"]
	);
}

#[test]
fn file_named_with_another_word_is_counted_or_told() {
	assert_eq!(
		read("Requires formatting: src/a.rs\nRequires formatting: src/b.rs\n"),
		[
			"error src/a.rs Requires formatting [-]",
			"error src/b.rs Requires formatting [-]",
		]
	);
	assert_eq!(
		read("would reformat src/a.rs\nlooked at src/b.rs\n"),
		["error src/a.rs would reformat [-]", "+1 more in the log"]
	);
}

#[test]
fn line_of_a_shell_is_read() {
	assert_eq!(
		read("script/open.sh: 4: Syntax error: \"fi\" unexpected\n"),
		["error script/open.sh:4 Syntax error: \"fi\" unexpected [-]"]
	);
	assert_eq!(
		read("ERROR|COMPILE_TIME_ERROR|UNDEFINED|/repo/src/a.rs|2|11|3|Undefined name 'x'.\n"),
		["error src/a.rs:2:11 Undefined name 'x' [-]"]
	);
}

#[test]
fn list_of_files_is_asked_only_for_a_path() {
	let count = Arc::new(AtomicUsize::new(0));
	let seen = Arc::clone(&count);
	let project_file = ProjectFile::new(move || {
		assert!(seen.fetch_add(1, Ordering::Relaxed) < 2);
		vec![PathBuf::from("src/a.rs")]
	});
	let read = |text: &str| {
		let request = GuessRequest {
			folder: Path::new("/repo"),
			project_file: &project_file,
			root: Path::new("/repo"),
		};
		guess(
			&ToolText::new(text.as_bytes().to_vec(), Vec::new()),
			request,
		)
	};
	assert_eq!(read("x\nnothing to see here\n").finding_list, []);
	assert_eq!(count.load(Ordering::Relaxed), 0);
	assert_eq!(read("src/a.rs:3: error: odd\n").finding_list.len(), 1);
	assert_eq!(read("src/a.rs:4: error: odd\n").finding_list.len(), 1);
	assert_eq!(count.load(Ordering::Relaxed), 1);
}
