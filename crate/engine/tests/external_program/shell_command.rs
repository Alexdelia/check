use std::env;
use std::fs;
use std::path::Path;

use insta::assert_snapshot;

use crate::project::Project;

const CHECK: &str = "[check.a]\ncommand = [\"judge\"]\ninput = [\"*.txt\"]\n";
const TOOL: &str = "export MARK=given TOKEN_COPY=\"$SECRET_TOKEN\"\necho \"noise $SECRET_TOKEN\"\nshift 2\nexec \"$@\"";

fn files_holding(folder: &Path, wanted: &[u8]) -> Vec<String> {
	fs::read_dir(folder)
		.unwrap()
		.map(|entry| entry.unwrap())
		.flat_map(|entry| {
			let path = entry.path();
			let kind = entry.file_type().unwrap();
			if kind.is_dir() {
				files_holding(&path, wanted)
			} else if kind.is_file()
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
	let folder_list = [project.path("bin")]
		.into_iter()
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
		assert_eq!(project.code(&["run", "full"]), 0);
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
	assert!(
		project.document(&["run", "json"])["warning"]
			.to_string()
			.contains("no-such-tool not found")
	);
	project.set("CI", "true");
	assert_eq!(project.code(&["run"]), 69);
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
