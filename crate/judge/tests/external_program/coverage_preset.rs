use crate::workspace::{Workspace, assert_failed, passed_note};

const SETTING: &str = "[check.coverage]\nconfig = \"nextest.toml\"\n";
const HALF: &str = "\npub fn half(number: u32) -> u32 {\n\tnumber / 2\n}\n";
const LIBRARY: &str =
	"pub fn double(number: u32) -> u32 {\n\tnumber * 2\n}\n\n#[cfg(test)]\nmod double_test;\n";

#[test]
fn covered_workspace_passes_and_is_recalled() {
	let workspace = Workspace::new(SETTING);
	assert_eq!(
		passed_note(&workspace.judge().judgment),
		"1 test, 1 of 1 binaries run, lines 100%"
	);
	assert_eq!(
		passed_note(&workspace.judge().judgment),
		"0 of 1 binaries run, lines 100%"
	);
}

#[test]
fn coverage_under_its_limit_fails_until_the_limit_or_the_tests_change() {
	let mut workspace = Workspace::new(SETTING);
	workspace.write("src/lib.rs", &format!("{LIBRARY}{HALF}"));
	for _ in 0_i32..2_i32 {
		let judgment = workspace.judge().judgment;
		assert_eq!(
			assert_failed(&judgment, false),
			"not covered: `half` lines 8-10"
		);
		assert!(!judgment.note.unwrap().contains("100%"));
	}
	workspace.setting = format!("{SETTING}function = 10.0\nline = 10.0\nregion = 10.0\n");
	drop(passed_note(&workspace.judge().judgment));
	SETTING.clone_into(&mut workspace.setting);
	drop(assert_failed(&workspace.judge().judgment, false));
	workspace.write(
		"tests/half.rs",
		"#[test]\nfn halved() {\n\tassert_eq!(part::half(4), 2);\n}\n",
	);
	assert!(passed_note(&workspace.judge().judgment).ends_with("lines 100%"));
}

#[test]
fn failing_test_fails_a_covered_workspace() {
	let workspace = Workspace::new(SETTING);
	workspace.write("src/lib.rs", &LIBRARY.replace("number * 2", "number * 3"));
	drop(assert_failed(&workspace.judge().judgment, true));
}
