use std::env;
use std::ffi::OsStr;
use std::fs;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};

use assert_cmd::Command;

use crate::project::{Ended, Project, ended, program_on_path};

const SETTING: &str = "[check.own]\ncommand = [\"own-tool\"]\nstage = \"commit\"\n";
const VARIABLE_SETTING: &str = "\
[check.own]
command = [\"bash\", \"-c\", \"test -e \\\"$PUB_CACHE/mark\\\"\"]
";

pub(crate) fn committed(project: &Project, text: &str, search_path: &Path) -> Ended {
	project.write("data.txt", text);
	let git = program_on_path("git");
	ended(
		project
			.sandboxed(Command::new(git), &project.root())
			.env("PATH", search_path)
			.args(["commit", "--all", "--message", "next"]),
	)
}

pub(crate) fn short_path(project: &Project) -> PathBuf {
	let folder = project.outside("short");
	fs::create_dir_all(&folder).unwrap();
	for name in ["bash", "git", "setsid"] {
		symlink(program_on_path(name), folder.join(name)).unwrap();
	}
	folder
}

pub(crate) fn installed(project: &Project, search_path: &Path) {
	let given = [
		search_path.as_os_str().to_owned(),
		env::var_os("PATH").unwrap(),
	];
	let told = ended(
		project
			.command(&project.root())
			.env("PATH", given.join(OsStr::new(":")))
			.args(["hook", "install"]),
	);
	assert_eq!(told.code, Some(0_i32), "{told:?}");
}

#[test]
fn commit_with_a_short_path_finds_the_program_of_the_terminal() {
	let project = Project::new(&[("check.toml", SETTING), ("data.txt", "one\n")]);
	let short = short_path(&project);
	let folder = project.fake_program("own-tool", "exit 0\n");
	let hook_folder = project.root().join(".git/hooks");
	installed(&project, &folder);
	assert!(hook_folder.join("pre-commit").exists());
	let told = committed(&project, "two\n", &short);
	assert_eq!(told.code, Some(0_i32), "{told:?}");
	drop(project.fake_program("own-tool", "exit 1\n"));
	let failed = committed(&project, "three\n", &short);
	assert_ne!(failed.code, Some(0_i32), "{failed:?}");
}

#[test]
fn environment_that_is_not_active_is_used_by_hand_and_by_the_hook() {
	let project = Project::new(&[
		("check.toml", SETTING),
		("data.txt", "one\n"),
		(".gitignore", ".venv\n"),
	]);
	let short = short_path(&project);
	project.write(".venv/pyvenv.cfg", "version = 3.13\n");
	let folder = project.fake_program("own-tool", "test -n \"$VIRTUAL_ENV\"\n");
	fs::create_dir_all(project.root().join(".venv/bin")).unwrap();
	fs::rename(
		folder.join("own-tool"),
		project.root().join(".venv/bin/own-tool"),
	)
	.unwrap();
	let told = project.check(&[]);
	assert_eq!(told.code, Some(0_i32), "{told:?}");
	let doctor = project.check(&["doctor"]);
	assert!(
		[doctor.output.as_str(), &doctor.error]
			.concat()
			.contains("python"),
		"{doctor:?}"
	);
	assert_eq!(project.check(&["hook", "install"]).code, Some(0_i32));
	let hooked = committed(&project, "two\n", &short);
	assert_eq!(hooked.code, Some(0_i32), "{hooked:?}");
}

#[test]
fn folder_of_a_tool_reaches_a_run_without_a_terminal() {
	let project = Project::new(&[("check.toml", VARIABLE_SETTING), ("data.txt", "one\n")]);
	let folder = project.outside("pub");
	fs::create_dir_all(&folder).unwrap();
	fs::write(folder.join("mark"), "").unwrap();
	assert_ne!(project.check(&["--force"]).code, Some(0_i32));
	let told = ended(
		project
			.command(&project.root())
			.env("PUB_CACHE", &folder)
			.args(["hook", "install"]),
	);
	assert_eq!(told.code, Some(0_i32), "{told:?}");
	let forced = project.check(&["--force"]);
	assert_eq!(forced.code, Some(0_i32), "{forced:?}");
}

#[test]
fn several_environments_are_told() {
	let project = Project::new(&[("check.toml", SETTING), ("data.txt", "one\n")]);
	drop(project.fake_program("own-tool", "exit 0\n"));
	for name in ["venv", "venv311"] {
		project.write(&format!("{name}/pyvenv.cfg"), "");
		project.write(&format!("{name}/bin/python"), "");
	}
	for argument_list in [["doctor"].as_slice(), &["--plan"]] {
		let told = project.check(argument_list);
		let text = [told.output.as_str(), &told.error].concat();
		assert!(
			text.contains("2 environments: venv, venv311"),
			"{argument_list:?} {told:?}"
		);
	}
}

#[test]
fn environment_of_the_terminal_is_told_by_doctor_without_one() {
	let project = Project::new(&[("check.toml", SETTING), ("data.txt", "one\n")]);
	drop(project.fake_program("own-tool", "exit 0\n"));
	let folder = project.outside("far");
	fs::create_dir_all(folder.join("bin")).unwrap();
	fs::write(folder.join("pyvenv.cfg"), "").unwrap();
	let told = ended(
		project
			.command(&project.root())
			.env("VIRTUAL_ENV", &folder)
			.args(["hook", "install"]),
	);
	assert_eq!(told.code, Some(0_i32), "{told:?}");
	let doctor = project.check(&["doctor"]);
	assert!(
		[doctor.output.as_str(), &doctor.error]
			.concat()
			.contains("python"),
		"{doctor:?}"
	);
}

#[test]
fn hooks_are_installed_when_the_terminal_cannot_be_remembered() {
	let project = Project::new(&[("check.toml", SETTING), ("data.txt", "one\n")]);
	let told = ended(
		project
			.command(&project.root())
			.env("CHECK_CACHE_DIR", "relative")
			.args(["hook", "install"]),
	);
	assert_eq!(told.code, Some(0_i32), "{told:?}");
	assert!(told.output.contains("pre-commit"), "{told:?}");
}

#[test]
fn active_environment_that_is_left_out_has_one_row_in_doctor() {
	let project = Project::new(&[("check.toml", SETTING), ("data.txt", "one\n")]);
	for name in [".venv", "venv311"] {
		project.write(&format!("{name}/pyvenv.cfg"), "");
		project.write(&format!("{name}/bin/python"), "");
	}
	let doctor = ended(
		project
			.command(&project.root())
			.env("VIRTUAL_ENV", project.root().join("venv311"))
			.arg("doctor"),
	);
	let text = [doctor.output.as_str(), &doctor.error].concat();
	assert!(text.contains("venv311 is active, .venv is used"), "{text}");
	assert_eq!(text.matches("OK python").count(), 1, "{text}");
}
