use insta::assert_snapshot;

use crate::project::Project;

#[test]
fn the_help_of_a_run() {
	assert_snapshot!(Project::sample().check(&["--help"]).output);
}

#[test]
fn the_help_of_every_command_is_short() {
	let project = Project::sample();
	for command in ["audit", "cache", "hook", "init", "list"] {
		let help = project.check(&[command, "-h"]);
		assert_eq!(help.code, Some(0_i32), "{help:?}");
		assert!(help.output.lines().count() < 30, "{command}: {help:?}");
	}
}
