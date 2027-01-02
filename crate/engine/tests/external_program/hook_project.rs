use std::fs::{self, Permissions};
use std::os::unix::fs::PermissionsExt as _;

use capture::{Call, Capture as _, Captured, System};

use crate::project::{Project, engine_program, program_on_path};

const SETTING: &str = "
preset = [\"final-newline\"]

[check.word]
command = [\"word\"]
file = [\"*.txt\"]
input = []
";
const WORD: &str = "
echo \"$*\" >>\"$top/word.log\"
grep -n bad \"$@\" && exit 1
exit 0
";

pub(crate) fn commit(project: &Project, argument_list: &[&str]) -> Captured {
	let commit = git_call(project)
		.argument_list(["commit", "--quiet", "--message", "next"])
		.argument_list(argument_list);
	System.run(&commit).unwrap()
}

pub(crate) fn git_call(project: &Project) -> Call {
	project.call(&[]).env_list().iter().fold(
		Call::new("git", project.root()).env_clear(),
		|known, entry| known.env(&entry.name, entry.value.clone().unwrap_or_default()),
	)
}

pub(crate) fn hook(project: &Project, name: &str, command: &str) {
	let path = project.root().join(".git/hooks").join(name);
	fs::create_dir_all(path.parent().unwrap()).unwrap();
	let shell = program_on_path("bash");
	fs::write(
		&path,
		format!("#!{shell}\n{command}\n", shell = shell.display()),
	)
	.unwrap();
	fs::set_permissions(path, Permissions::from_mode(0o755)).unwrap();
}

pub(crate) fn project() -> Project {
	let project = Project::new(SETTING);
	project.tool("word", WORD);
	hook(
		&project,
		"pre-commit",
		&format!(
			"exec {program} hook pre-commit",
			program = engine_program().display()
		),
	);
	project
}

pub(crate) fn revision(project: &Project) -> String {
	project
		.run("git", &["rev-parse", "HEAD"])
		.text()
		.trim()
		.to_owned()
}
