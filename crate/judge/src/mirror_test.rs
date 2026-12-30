use std::fs;
use std::path::Path;

use capture::{Call, StepEnd};
use verdict::Subject;

use crate::test_support::{Bench, FakeTool, ran};

const LOCK: &str = "Cargo.lock";

fn bench() -> Bench {
	let mut bench = Bench::new(&["resolve"], vec![Subject::Project]);
	bench.command.rewritten_name_list = vec![LOCK.to_owned()];
	bench.write("a b.txt", "inside");
	bench.write("../side/c.txt", "beside");
	bench.write("part/d.txt", "below");
	bench
}

fn resolve(call: &Call) -> StepEnd {
	fs::write(call.directory().join(LOCK), "new").unwrap();
	ran(0, "")
}

fn text(folder: &Path, name: &str) -> String {
	fs::read_to_string(folder.join(name)).unwrap()
}

#[test]
fn tool_writes_its_own_copy_and_sees_the_rest_in_place() {
	let bench = bench();
	bench.write(LOCK, "old");
	let judgment = bench.judge(&FakeTool::new(|call| {
		let folder = call.directory();
		assert_eq!(text(folder, LOCK), "old");
		assert_eq!(text(folder, "a b.txt"), "inside");
		assert_eq!(text(folder, "../side/c.txt"), "beside");
		assert_eq!(text(folder, "part/d.txt"), "below");
		resolve(call)
	}));
	assert!(judgment.passed(), "{judgment:#?}");
	assert_eq!(text(&bench.root(), LOCK), "old");
	assert_eq!(text(&bench.root(), "../side/c.txt"), "beside");
	assert_eq!(fs::read_dir(bench.scratch()).unwrap().count(), 0);
}

#[test]
fn file_the_project_lacks_is_not_left_there() {
	let bench = bench();
	assert!(bench.judge(&FakeTool::new(resolve)).passed());
	assert!(!bench.root().join(LOCK).exists());
}

#[test]
fn every_folder_above_the_run_has_its_own_copy() {
	let bench = bench().directory("part");
	bench.write(LOCK, "old");
	let judgment = bench.judge(&FakeTool::new(|call| {
		assert_eq!(text(call.directory(), "d.txt"), "below");
		fs::write(call.directory().join("..").join(LOCK), "new").unwrap();
		resolve(call)
	}));
	assert!(judgment.passed(), "{judgment:#?}");
	assert_eq!(text(&bench.root(), LOCK), "old");
	assert!(!bench.root().join("part").join(LOCK).exists());
}

#[test]
fn repair_writes_the_file_of_the_project() {
	let mut bench = bench();
	bench.command.fix = Some(vec!["resolve".to_owned()]);
	bench.write(LOCK, "old");
	drop(bench.repair(&FakeTool::new(resolve)));
	assert_eq!(text(&bench.root(), LOCK), "new");
}
