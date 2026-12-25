use std::ffi::OsStr;
use std::os::unix::ffi::OsStrExt as _;

use rewrite::{Applied, Rewrite};
use setting::{Check, Kind, ToolFormat};
use verdict::JudgeEnd;

use crate::project::{Project, failed_list};

const NAME_LIST: [&[u8]; 6] = [
	b"plain",
	b"with space",
	b"-dash",
	b"new\nline",
	b"\xff\xfe",
	b"sub/$(touch oops)",
];

const SORT_COPY: &str = r#"
shift 0
for file in "$@"; do
	mapfile -t line <"$file"
	printf '%s\n' "${line[@]}" | sort >"$file.new"
	cat "$file.new" >"$file"
done
"#;

fn bash(project: &Project, script: &str, stdin: bool) -> Check {
	let check = project.check("[check.sort]\nformat = [\"bash\"]\ninput = []\n");
	let argv = ["bash", "-c", script, "bash"].map(str::to_owned).to_vec();
	Check {
		kind: Kind::Format(ToolFormat {
			argv,
			stdin,
			..ToolFormat::default()
		}),
		..check
	}
}

fn broken_message(rewrite: &Rewrite) -> &str {
	let JudgeEnd::Broken(breakage) = &rewrite.judgment.end else {
		panic!("not broken: {end:?}", end = rewrite.judgment.end);
	};
	&breakage.message
}

#[test]
fn script_repairs_files_of_any_name_in_both_modes() {
	for (script, stdin) in [(SORT_COPY, false), ("LC_ALL=C exec sort", true)] {
		let project = Project::new();
		let path_list = NAME_LIST.map(OsStr::from_bytes);
		for path in path_list {
			project.write(path, "b\r\na\r\n");
		}
		let check = bash(&project, script, stdin);

		let rewrite = project.judge(&check, &path_list);

		assert_eq!(rewrite.judgment.end, JudgeEnd::Judged);
		assert_eq!(rewrite.change_list.len(), NAME_LIST.len());
		for change in &rewrite.change_list {
			assert_eq!(change.apply(project.place()).unwrap(), Applied::Written);
			assert_eq!(project.read(&change.path), b"a\r\nb\r\n");
		}
		assert!(project.judge(&check, &path_list).judgment.passed());
		assert_eq!(project.name_list().len(), NAME_LIST.len() + 1);
		assert_eq!(project.scratch_count(), 0);
	}
}

#[test]
fn script_that_writes_half_and_crashes_changes_nothing() {
	let project = Project::new();
	project.write("a", "whole\n");
	project.write("b", "whole\n");
	let path_list = ["a", "b"].map(OsStr::new);
	let half = bash(
		&project,
		"for file in \"$@\"; do printf wh >\"$file\"; done; echo died >&2; exit 4",
		false,
	);
	let killed = bash(
		&project,
		"for file in \"$@\"; do printf wh >\"$file\"; done; kill -9 $$",
		false,
	);

	let failed = project.judge(&half, &path_list);
	let broken = project.judge(&killed, &path_list);

	assert_eq!(failed_list(&failed), ["a: died", "b: died"]);
	assert!(broken_message(&broken).starts_with("bash was killed by a signal on "));
	for rewrite in [failed, broken] {
		assert_eq!(rewrite.change_list, []);
		assert_eq!(rewrite.judgment.passed_list, []);
	}
	assert_eq!(project.read("a"), b"whole\n");
	assert_eq!(project.scratch_count(), 0);
}

#[test]
fn script_that_breaks_other_files_or_modes_only_touches_its_copies() {
	let project = Project::new();
	project.write("a", "a\n");
	project.write("b", "b\n");
	let mode = "chmod 755 a; echo new >created";
	let removing = "rm b";

	let harmless = project.judge(&bash(&project, mode, false), &["a", "b"].map(OsStr::new));
	let harmful = project.judge(
		&bash(&project, removing, false),
		&["a", "b"].map(OsStr::new),
	);

	assert!(harmless.judgment.passed());
	assert_eq!(broken_message(&harmful), "bash removed b");
	assert_eq!(project.read("b"), b"b\n");
	assert_eq!(project.name_list().len(), 3);
}

#[test]
fn script_that_does_not_read_its_input_is_judged_on_what_it_prints() {
	let project = Project::new();
	project.write("a", "line of text\n".repeat(20_000));
	let silent = bash(&project, "exec <&-", true);
	let short = bash(&project, "exec <&-; echo short", true);

	assert_eq!(
		broken_message(&project.judge(&silent, &[OsStr::new("a")])),
		"bash printed nothing for a"
	);
	assert_eq!(
		failed_list(&project.judge(&short, &[OsStr::new("a")])),
		["a:1: not formatted"]
	);
}
