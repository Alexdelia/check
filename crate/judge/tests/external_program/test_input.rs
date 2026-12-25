use crate::steady_step::SteadyStep;
use crate::workspace::{Workspace, assert_failed, passed_note};

const HIDDEN_READ: &str = "#[test]\nfn more() {\n\tlet folder = [\"../pa\", \"rt\"].concat();\n\tlet text = std::fs::read_to_string(std::path::Path::new(&folder).join(\"value\")).unwrap();\n\tassert_eq!(text.trim(), \"8\");\n}\n";
const LOCK: &str = "version = 4\n\n[[package]]\nname = \"part\"\nversion = \"0.1.0\"\n\n[[package]]\nname = \"side\"\nversion = \"0.1.0\"\n";
const MANIFEST: &str = "[workspace]\nmembers = [\"part\", \"side\"]\nresolver = \"3\"\n";
const SETTING: &str = "[check.test]\nconfig = \"nextest.toml\"\ninput = [\"part/value\"]\n";
const SETTING_WITHOUT_INPUT: &str = "[check.test]\nconfig = \"nextest.toml\"\n";
const UNCHANGED: &str = "0 of 3 binaries run";

fn workspace(setting: &str) -> Workspace {
	let workspace = Workspace::new(setting);
	workspace.write("Cargo.toml", MANIFEST);
	workspace.write("Cargo.lock", LOCK);
	for name in ["part", "side"] {
		workspace.write(
			&format!("{name}/Cargo.toml"),
			&format!("[package]\nname = \"{name}\"\nversion = \"0.1.0\"\nedition = \"2024\"\n"),
		);
		workspace.write(&format!("{name}/src/lib.rs"), "");
	}
	workspace.write("part/value", "8\n");
	workspace.write("side/tests/more.rs", HIDDEN_READ);
	workspace
}

#[test]
fn input_named_by_the_check_runs_the_tests_again() {
	let workspace = workspace(SETTING);
	drop(passed_note(&workspace.judge().judgment));
	assert_eq!(passed_note(&workspace.judge().judgment), UNCHANGED);
	workspace.write("part/value", "9\n");
	drop(assert_failed(&workspace.judge().judgment, true));
	workspace.write("part/value", "8\n");
	assert_eq!(passed_note(&workspace.judge().judgment), UNCHANGED);
}

#[test]
fn file_of_another_package_is_seen_only_when_it_is_named() {
	let workspace = workspace(SETTING_WITHOUT_INPUT);
	drop(passed_note(&workspace.judge().judgment));
	workspace.write("part/value", "9\n");
	assert_eq!(
		passed_note(&workspace.judge().judgment),
		"0 tests, 1 of 3 binaries run"
	);
}

#[test]
fn input_changed_while_the_tests_run_and_put_back_is_not_remembered() {
	let workspace = workspace(SETTING);
	let step = SteadyStep::with(|_, step| {
		if step.label == "test" {
			workspace.write("part/value", "8\n\n");
		}
		None
	});
	drop(passed_note(&workspace.judge_with(&step).judgment));
	workspace.write("part/value", "8\n");
	assert_eq!(
		passed_note(&workspace.judge().judgment),
		"1 test, 3 of 3 binaries run"
	);
}
