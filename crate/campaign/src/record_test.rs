use std::fs::{self, OpenOptions};
use std::io::Write as _;

use crate::answer::Answer;
use crate::record::{StepRecord, WalkFolder};
use crate::truth::PlainMap;
use crate::walk_run::start_step;

fn record() -> StepRecord {
	StepRecord {
		answer: Answer::default(),
		damage: Vec::new(),
		difference: Vec::new(),
		disturbed: Vec::new(),
		is_from_nothing: false,
		step: start_step(),
		truth: PlainMap::new(),
		without_truth: Vec::new(),
	}
}

#[test]
fn a_line_cut_in_the_middle_is_taken_away() {
	let root = tempfile::tempdir().expect("no folder");
	let folder = WalkFolder {
		root: root.path().to_path_buf(),
	};
	folder.append(&record()).expect("not written");
	let path = root.path().join("step.jsonl");
	let whole = fs::read(&path).expect("not read");
	OpenOptions::new()
		.append(true)
		.open(&path)
		.and_then(|mut file| file.write_all(&whole[..40]))
		.expect("not written");
	assert_eq!(folder.kept_step_list().expect("not read"), [record()]);
	assert_eq!(fs::read(&path).expect("not read"), whole);
	folder.append(&record()).expect("not written");
	assert_eq!(folder.kept_step_list().expect("not read").len(), 2);
}

#[test]
fn a_broken_line_in_the_middle_is_an_error() {
	let root = tempfile::tempdir().expect("no folder");
	fs::write(root.path().join("step.jsonl"), "{\n{}\n").expect("not written");
	let folder = WalkFolder {
		root: root.path().to_path_buf(),
	};
	drop(folder.kept_step_list().unwrap_err());
}
