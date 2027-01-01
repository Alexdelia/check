use std::env;
use std::fs;
use std::iter;
use std::path::Path;

use insta::assert_snapshot;

use crate::project::Project;

const CHECK: &str = "[check.a]\ncommand = [\"judge\"]\ninput = [\"*.txt\"]\n";
const TOOL: &str = "export MARK=given TOKEN_COPY=\"$SECRET_TOKEN\" CALLED=\"$*\" PLACE=\"$TMPDIR\"\necho \"$SECRET_TOKEN\" >\"$(mktemp)\"\necho \"noise $SECRET_TOKEN\"\nshift 2\nexec \"$@\"";

fn files_holding(folder: &Path, wanted: &[u8]) -> Vec<String> {
	fs::read_dir(folder)
		.unwrap()
		.map(|entry| entry.unwrap())
		.flat_map(|entry| {
			let path = entry.path();
			if entry.file_type().unwrap().is_dir() {
				files_holding(&path, wanted)
			} else if path.is_file()
				&& fs::read(&path)
					.unwrap()
					.windows(wanted.len())
					.any(|part| part == wanted)
			{
				vec![path.display().to_string()]
			} else {
				Vec::new()
			}
		})
		.collect()
}

fn project(shell: &str) -> Project {
	let project = Project::new(&format!("[shell]\n{shell}\n\n{CHECK}"));
	project.write("a.txt", "a\n");
	project.git(&["add", "--all"]);
	project.tool("judge", "printf '%s\\n' \"$MARK\" >>\"$top/seen\"");
	project
}

fn without_nix(project: &mut Project) {
	let search_path = env::var_os("PATH").unwrap();
	let folder_list = iter::once(project.path("bin"))
		.chain(env::split_paths(&search_path))
		.filter(|folder| !folder.join("nix").exists());
	project.set("PATH", env::join_paths(folder_list).unwrap());
}

#[test]
fn check_sees_what_the_command_gives_and_a_secret_stays_in_memory() {
	let mut project =
		project("command = [\"tool\", \"exec\", \"--\"]\npass_env = [\"SECRET_TOKEN\"]");
	project.set("SECRET_TOKEN", "hunter2-of-the-test");
	project.tool("tool", TOOL);

	for _ in 0_i32..2_i32 {
		assert_eq!(project.code(&["run", "full"]), 0_i32);
	}
	drop(project.document(&["run", "full", "json"]));

	assert_eq!(fs::read_to_string(project.path("seen")).unwrap(), "given\n");
	assert_eq!(files_holding(&project.path(""), b"hunter2"), [""; 0]);
}

#[test]
fn command_that_fails_is_a_red_shell_and_nothing_is_judged_without_it() {
	let project = project("command = [\"tool\", \"exec\", \"--\"]");
	project.tool(
		"tool",
		"echo \"tool: error $PWD/.envrc is blocked. Run tool allow\" >&2\nexit 1",
	);

	assert_snapshot!("blocked_command", project.shown(&["run", "full"]));
	assert!(!project.path("seen").exists());
}

#[test]
fn absent_command_is_told_right_above_the_last_line_also_on_stored_results() {
	let mut project = project("command = [\"no-such-tool\", \"--\"]");
	project.write("b.txt", "b\n");

	let first = project.shown(&["run"]);
	let stored = project.shown(&["run"]);
	assert_snapshot!("absent_command", first);
	assert_snapshot!("absent_command_stored", stored);
	assert_snapshot!("absent_command_full", project.shown(&["run", "full"]));
	assert_snapshot!("absent_command_plan", project.shown(&["run", "plan"]));
	for argument_list in [["run", "json"].as_slice(), &["run", "plan", "json"]] {
		let warning = project.document(argument_list)["warning"].to_string();
		assert_eq!(
			warning.matches("no-such-tool not found").count(),
			1,
			"{warning}"
		);
	}
	project.set("CI", "true");
	assert_eq!(project.code(&["run"]), 69_i32);
}

#[test]
fn nix_check_without_nix_is_left_out_and_fails_a_strict_run() {
	let mut project = Project::new("preset = [\"final-newline\", \"nix-flake\"]\n");
	project.write("flake.nix", "{ }\n");
	project.git(&["add", "--all"]);
	without_nix(&mut project);

	assert_snapshot!("nix_check_left_out", project.shown(&["run"]));
	assert_snapshot!("nix_check_full", project.shown(&["run", "full"]));
}

#[test]
fn cause_of_a_dev_shell_that_holds_the_setting_is_shown_with_its_log() {
	let project = Project::new("[shell]\nnix = true\nconfig = true\n");
	project.write("flake.nix", "{ }\n");
	project.git(&["add", "--all"]);
	project.tool(
		"nix",
		"printf '%s\\n' \"error: cannot build 'own-tool.drv'\" '       Last 1 log lines:' '       > important cause' >&2\nexit 1",
	);

	let shown = project.shown(&["run"]);
	let told = "error: the dev shell with the setting does not build: cannot build 'own-tool.drv'\nLast 1 log lines:\n> important cause\nlog: ";
	assert!(shown.contains(told), "{shown}");
	assert!(
		shown
			.trim_end()
			.ends_with("/setting-failure.log\nexit Some(78)"),
		"{shown}"
	);
	let document = project.document(&["run", "json"]).to_string();
	assert!(document.contains("setting-failure.log"), "{document}");
}
