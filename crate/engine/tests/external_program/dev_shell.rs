use std::fs;

use insta::assert_snapshot;

use crate::project::Project;
use crate::started::{Started, is_alive};

const BUILD: &str = "sleep 600 &\necho \"$$ $!\" >\"$top/started\"\nread -r answer <\"$top/gate\"";

const SETTING: &str = "
preset = [\"final-newline\"]

[shell]
nix = true

[check.a]
command = [\"tool\"]
input = [\"*.txt\"]
";

#[test]
fn dev_shell_that_fails_leaves_the_policies_and_ends_red() {
	let project = Project::new(SETTING);
	project.write("flake.nix", "{ }\n");
	project.write("flake.lock", "{}\n");
	project.write("a.txt", "no end");
	project.git(&["add", "--all"]);
	project.tool(
		"nix",
		"echo \"error: undefined variable 'shelcheck'\" >&2\necho \"at $PWD/flake.nix:3:7:\" >&2\nexit 1",
	);

	assert_snapshot!("dev_shell", project.shown(&["run", "full"]));
	let document = project.document(&["run", "full", "json"]);
	assert_eq!(document["passed"], false);
	assert_eq!(
		document["error"]["message"],
		"undefined variable 'shelcheck'"
	);
}

#[test]
fn interrupt_stops_the_build_of_the_dev_shell_with_its_children() {
	for json in [false, true] {
		let project = Project::new(SETTING);
		project.write("flake.nix", "{ }\n");
		project.write("flake.lock", "{}\n");
		project.write("a.txt", "a\n");
		project.git(&["add", "--all"]);
		project.tool("nix", BUILD);
		drop(project.fifo("started"));
		drop(project.fifo("gate"));
		let argument_list: &[&str] = if json {
			&["run", "full", "json"]
		} else {
			&["run", "full"]
		};
		let run = Started::new(&project, "run", argument_list);
		let text = fs::read_to_string(project.path("started")).unwrap();
		let pid_list: Vec<&str> = text.split_whitespace().collect();
		run.signal(&project, "-INT");
		let captured = run.end();

		assert_eq!(captured.code, Some(130_i32));
		assert_eq!(pid_list.len(), 2);
		assert!(!pid_list.iter().any(|pid| is_alive(pid)));
		if json {
			let document: serde_json::Value = serde_json::from_slice(&captured.stdout).unwrap();
			assert_eq!(document["passed"], false);
		} else {
			assert_snapshot!("interrupted_build", project.masked(&captured));
		}
	}
}
