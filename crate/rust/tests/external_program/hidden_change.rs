use std::path::PathBuf;

use crate::plain::judged_like_plain;
use crate::sandbox::Sandbox;

const NONE: [&str; 0] = [];

#[test]
fn edit_with_an_old_time_is_built() {
	let sandbox = Sandbox::without_coverage();
	sandbox.touch_old("part/src/lib.rs");
	assert!(judged_like_plain(&sandbox).report().passed);
	sandbox.replace("part/src/lib.rs", "number * 2", "number * 3");
	sandbox.touch_old("part/src/lib.rs");
	let changed = judged_like_plain(&sandbox);
	assert_eq!(changed.report().test_failed, 2);
	assert_eq!(changed.label_list, ["clean", "build", "metadata", "test"]);
}

#[test]
fn source_that_is_only_read_as_text_is_data() {
	let sandbox = Sandbox::without_coverage();
	sandbox.write("part/src/template.rs", "one");
	sandbox.replace(
		"part/src/part_test.rs",
		"use std::fs;\n",
		"use std::fs;\n\n#[test]\nfn template() {\n\tlet path = concat!(env!(\"CARGO_MANIFEST_DIR\"), \"/src/template.rs\");\n\tassert_eq!(fs::read_to_string(path).unwrap(), \"one\");\n}\n",
	);
	assert!(judged_like_plain(&sandbox).report().passed);
	sandbox.write("part/src/template.rs", "two");
	assert!(!judged_like_plain(&sandbox).report().passed);
}

#[test]
fn started_example_is_a_program_of_the_test() {
	let sandbox = Sandbox::without_coverage();
	sandbox.write(
		"part/examples/show.rs",
		"fn main() {\n\tprintln!(\"{}\", 1 + 1);\n}\n",
	);
	sandbox.write(
		"part/tests/show.rs",
		"use std::process::Command;\n\n#[test]\nfn shown() {\n\tlet test = std::env::current_exe().unwrap();\n\tlet example = test.ancestors().map(|folder| folder.join(\"examples/show\")).find(|path| path.is_file()).unwrap();\n\tlet output = Command::new(example).output().unwrap();\n\tassert_eq!(output.stdout, b\"2\\n\");\n}\n",
	);
	assert!(judged_like_plain(&sandbox).report().passed);
	sandbox.replace("part/examples/show.rs", "1 + 1", "1 + 2");
	let changed = judged_like_plain(&sandbox);
	assert_eq!(changed.report().test_failed, 1);
	assert!(changed.run_list().contains(&"part::show"));
}

#[test]
fn started_program_of_a_dependency_is_a_program_of_the_test() {
	let sandbox = Sandbox::without_coverage();
	sandbox.write(
		"part/src/bin/helper.rs",
		"fn main() {\n\tprintln!(\"a\");\n}\n",
	);
	sandbox.write("part/tests/any.rs", "#[test]\nfn any() {}\n");
	sandbox.write(
		"tool/tests/helper.rs",
		"use std::process::Command;\n\n#[test]\nfn helped() {\n\tlet tool = std::path::Path::new(env!(\"CARGO_BIN_EXE_tool\"));\n\tlet output = Command::new(tool.with_file_name(\"helper\")).output().unwrap();\n\tassert_eq!(output.stdout, b\"a\\n\");\n}\n",
	);
	assert!(judged_like_plain(&sandbox).report().passed);
	sandbox.replace("part/src/bin/helper.rs", "\"a\"", "\"b\"");
	let changed = judged_like_plain(&sandbox);
	assert_eq!(changed.report().test_failed, 1);
	assert_eq!(
		changed.run_list(),
		[
			"part",
			"part::any",
			"part::bin/helper",
			"tool::helper",
			"tool::run"
		]
	);
}

#[test]
fn source_git_does_not_track_is_named_and_nothing_is_stored() {
	let mut sandbox = Sandbox::without_coverage();
	sandbox.write("made.txt", "42");
	sandbox.ignored_list.push("made.txt");
	sandbox.replace(
		"part/src/lib.rs",
		"number * 2",
		"number * 2 + 0 * include_str!(\"../../made.txt\").len() as u32",
	);
	for _ in 0_i32..2_i32 {
		let outcome = judged_like_plain(&sandbox);
		assert!(outcome.report().passed);
		assert_eq!(
			outcome.report().unkeyed_input_list,
			[PathBuf::from("made.txt")]
		);
		assert_eq!(outcome.report().binary_run, 3);
	}
}

#[test]
fn two_worktrees_share_verdicts_and_never_a_wrong_one() {
	let mut sandbox = Sandbox::without_coverage();
	assert!(judged_like_plain(&sandbox).report().passed);
	sandbox.copy_project("other");
	sandbox.place = "other";
	sandbox.target = "other-target";
	assert!(judged_like_plain(&sandbox).report().passed);
	sandbox.write("part/answer.snap", "43");
	assert_eq!(judged_like_plain(&sandbox).report().test_failed, 1);
	sandbox.place = "project";
	sandbox.target = "target";
	let first = judged_like_plain(&sandbox);
	assert!(first.report().passed);
	assert_eq!(first.run_list(), NONE);
}

#[test]
fn text_of_a_compiled_source_is_read_by_the_tests_of_its_package() {
	let sandbox = Sandbox::without_coverage();
	sandbox.write(
		"part/tests/text.rs",
		"#[test]\nfn text() {\n\tassert!(!std::fs::read_to_string(\"src/lib.rs\").unwrap().contains(\"later\"));\n}\n",
	);
	assert!(judged_like_plain(&sandbox).report().passed);
	sandbox.replace(
		"part/src/lib.rs",
		"mod part_test;\n",
		"mod part_test;\n// later\n",
	);
	let changed = judged_like_plain(&sandbox);
	assert_eq!(changed.report().test_failed, 1);
	assert_eq!(changed.run_list(), ["part", "part::text"]);
}
