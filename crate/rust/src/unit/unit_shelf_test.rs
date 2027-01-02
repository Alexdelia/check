use std::fs;
use std::time::SystemTime;

use crate::test_support::unit_folder::{FakeLayout, NEW, OLD, UnitProject, later};

const LEAF: &str = "1111111111111111";
const SCRIPT: &str = "2222222222222222";
const USER: &str = "3333333333333333";

fn built(layout: FakeLayout) -> UnitProject {
	let project = UnitProject::new(layout);
	project.write("one/src/lib.rs", "fn one() {}");
	project.write("two/build.rs", "fn main() {}");
	project.compiled("one", LEAF, &["one/src/lib.rs"]);
	project.script_run("two", SCRIPT, "cargo:rerun-if-changed=asked");
	project.record();
	project
}

#[test]
fn touched_source_keeps_its_unit_and_every_file_gets_1_time() {
	for layout in [NEW, OLD] {
		let project = built(layout);
		project.write("one/src/lib.rs", "fn one() {}");
		let moment = later(2_500_000);
		project.settle(moment);

		assert!(project.holds(LEAF), "{layout:?}");
		assert!(project.holds(SCRIPT), "{layout:?}");
		for path in project.unit_file_list(LEAF) {
			assert_eq!(
				fs::metadata(&path).unwrap().modified().unwrap(),
				moment,
				"{path:?}"
			);
		}
		project.settle(moment);
		assert!(project.holds(LEAF));
	}
}

#[test]
fn other_content_under_an_old_time_makes_1_unit_old() {
	for layout in [NEW, OLD] {
		let project = built(layout);
		project.write_as_of("one/src/lib.rs", "fn one() { 1; }", SystemTime::UNIX_EPOCH);
		project.settle_now();

		assert!(!project.holds(LEAF), "{layout:?}");
		assert!(project.holds(SCRIPT), "{layout:?}");
	}
}

#[test]
fn file_a_build_script_asked_for_is_seen_when_it_appears() {
	for layout in [NEW, OLD] {
		let project = built(layout);
		project.write("two/asked", "");
		project.settle_now();

		assert!(!project.holds(SCRIPT), "{layout:?}");
		assert!(!project.has_instruction("two", SCRIPT), "{layout:?}");
		assert!(project.holds(LEAF), "{layout:?}");
	}
}

#[test]
fn configuration_of_clippy_made_later_is_seen() {
	let project = built(NEW);
	project.write("clippy.toml", "");
	project.settle_now();

	assert!(!project.holds(LEAF));
}

#[test]
fn unit_that_was_built_since_its_record_is_made_old() {
	for layout in [NEW, OLD] {
		let project = built(layout);
		project.compiled("one", LEAF, &["one/src/lib.rs"]);
		project.settle_now();

		assert!(!project.holds(LEAF), "{layout:?}");
	}
}

#[test]
fn unfinished_unit_gets_no_record() {
	let project = built(NEW);
	project.unfinished("one", LEAF);
	project.record();
	project.settle_now();

	assert!(!project.holds(LEAF));
}

#[test]
fn unit_whose_source_moved_during_the_build_gets_no_record() {
	let project = UnitProject::new(NEW);
	project.compiled("one", LEAF, &["one/src/lib.rs"]);
	project.record_since(SystemTime::UNIX_EPOCH);
	project.settle_now();

	assert!(!project.holds(LEAF));
}

#[test]
fn without_a_trace_code_that_runs_counts_every_listed_file() {
	let mut project = built(NEW);
	project.list("README.md", "new");
	project.settle_now();

	assert!(!project.holds(SCRIPT));
	assert!(project.holds(LEAF));
	assert!(!project.is_known_whole());
}

#[test]
fn force_makes_every_unit_old() {
	let project = built(OLD);
	project.force();

	assert!(!project.holds(LEAF));
	assert!(!project.holds(SCRIPT));
}

#[test]
fn unit_older_than_a_dependency_built_alone_is_made_old() {
	for layout in [NEW, OLD] {
		let project = built(layout);
		project.compiled("other", USER, &[]);
		project.needs("other", USER, LEAF);
		project.record();
		project.settle_now();
		assert!(project.holds(USER), "{layout:?}");

		project.write("one/src/lib.rs", "fn one() { 1; }");
		project.settle_now();
		assert!(project.holds(USER), "{layout:?}");
		project.compiled("one", LEAF, &["one/src/lib.rs"]);
		project.move_to(LEAF, later(2_200_001));
		project.record();
		project.settle(later(2_300_000));

		assert!(project.holds(LEAF), "{layout:?}");
		assert!(!project.holds(USER), "{layout:?}");
	}
}
