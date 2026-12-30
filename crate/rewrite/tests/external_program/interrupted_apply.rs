use std::env;
use std::ffi::OsString;
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use capture::{Call, Capture as _, Captured, System};
use rewrite::{Applied, ApplyPlace, FileChange};
use tree::{DraftLedger, Tree};

use crate::project::Project;

const APPLY_TEST: &str = "interrupted_apply::apply_in_the_folder_of_the_environment";
const FOLDER_NAME: &str = "CHECK_REWRITE_APPLY_FOLDER";
const LIMITED: &str = "ulimit -f 64; exec \"$@\"";
const SIGNAL_IGNORED: &str = "trap '' XFSZ; ulimit -f 64; exec \"$@\"";

fn apply_under(script: &str, project: &Project) -> Captured {
	let folder: OsString = project.root().into();
	System
		.run(
			&Call::new("bash", project.root())
				.env(FOLDER_NAME, folder)
				.argument_list(["-c", script, "bash"])
				.argument(env::current_exe().unwrap())
				.argument_list(["--exact", APPLY_TEST]),
		)
		.unwrap()
}

fn small(path: &str) -> FileChange {
	FileChange {
		content: b"formatted\n".to_vec(),
		judged: b"judged\n".to_vec(),
		path: path.into(),
	}
}

#[test]
fn apply_in_the_folder_of_the_environment() {
	let Some(folder) = env::var_os(FOLDER_NAME).map(PathBuf::from) else {
		return;
	};
	let ledger = DraftLedger::new(folder.with_file_name("draft"));
	let place = ApplyPlace {
		ledger: &ledger,
		root: &folder,
		thread_count: 2,
	};
	assert_eq!(small("first").apply(place).unwrap(), Applied::Written);
	let large = FileChange {
		content: vec![b'x'; 1024 * 1024],
		..small("second")
	};
	let cause = large.apply(place).unwrap_err();
	fs::write(
		folder.join("told"),
		format!("{kind:?}", kind = cause.kind()),
	)
	.unwrap();
}

#[test]
fn full_disk_leaves_the_file_and_no_draft() {
	let project = Project::new();
	project.write("first", "judged\n");
	project.write("second", "judged\n");

	let captured = apply_under(SIGNAL_IGNORED, &project);

	assert!(captured.passed(), "{text}", text = captured.text());
	assert_eq!(
		project.read("told"),
		format!("{kind:?}", kind = ErrorKind::FileTooLarge).as_bytes()
	);
	assert_eq!(project.read("first"), b"formatted\n");
	assert_eq!(project.read("second"), b"judged\n");
	assert_eq!(
		project.name_list(),
		["first", "second", "told"].map(PathBuf::from)
	);
}

#[test]
fn killed_process_leaves_whole_files_and_its_draft_goes_with_the_next_sweep() {
	let project = Project::new();
	project.write("first", "judged\n");
	project.write("second", "judged\n");

	let captured = apply_under(LIMITED, &project);

	assert!(!captured.passed());
	assert_eq!(project.read("first"), b"formatted\n");
	assert_eq!(project.read("second"), b"judged\n");
	assert_eq!(project.name_list().len(), 3);
	project.write(".check-1-abcdef", "mine\n");
	project
		.place()
		.ledger
		.sweep(project.root(), &|| Some(Tree::default()));
	assert_eq!(
		project.name_list(),
		[".check-1-abcdef", "first", "second"].map(Path::new)
	);
	assert_eq!(
		small("second").apply(project.place()).unwrap(),
		Applied::Written
	);
	assert_eq!(project.read("second"), b"formatted\n");
}
