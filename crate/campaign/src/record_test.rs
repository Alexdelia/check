use std::fs::{self, OpenOptions};
use std::io::Write as _;

use crate::answer::Answer;
use crate::asked::{Asked, OpenStep};
use crate::record::{StepRecord, WalkFolder};
use crate::truth::PlainMap;
use crate::walk_run::start_step;

fn record() -> StepRecord {
	StepRecord {
		answer: Answer::default(),
		damage: Vec::new(),
		difference: Vec::new(),
		disturbed: Vec::new(),
		flaky: Vec::new(),
		is_from_nothing: false,
		is_hit: None,
		step: start_step(),
		truth: PlainMap::new(),
		unsteady: Vec::new(),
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

#[test]
fn reading_a_walk_that_still_writes_changes_nothing() {
	let root = tempfile::tempdir().expect("no folder");
	let folder = WalkFolder {
		root: root.path().to_path_buf(),
	};
	folder.append(&record()).expect("not written");
	let path = root.path().join("step.jsonl");
	let mut growing = fs::read(&path).expect("not read");
	growing.extend_from_within(..40);
	fs::write(&path, &growing).expect("not written");
	assert_eq!(folder.step_list().expect("not read"), [record()]);
	assert_eq!(fs::read(&path).expect("not read"), growing);
}

#[test]
fn an_open_step_keeps_the_texts_a_line_of_the_walk_does_not() {
	let root = tempfile::tempdir().expect("no folder");
	let folder = WalkFolder {
		root: root.path().to_path_buf(),
	};
	assert_eq!(folder.open_step().expect("not read"), None);
	let answer = Answer {
		raw: "thread panicked".to_owned(),
		..Answer::default()
	};
	let open = OpenStep {
		asked: Asked {
			answer: answer.clone(),
			..Asked::default()
		},
		is_from_nothing: true,
		step: start_step(),
	};
	folder.write_open(&open).expect("not written");
	assert_eq!(folder.open_step().expect("not read"), Some(open));
	let told = StepRecord { answer, ..record() };
	folder.append(&told).expect("not written");
	assert_eq!(folder.step_list().expect("not read"), [record()]);
}
