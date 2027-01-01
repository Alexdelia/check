use std::env;
use std::fs;

use crate::cargo_project::cargo_project;
use crate::gate::{HOOK, LOG, when_changed};
use crate::moved_package::{NOT_COMPARED, RECORD};
use crate::project::Project;
use crate::started::{Started, wait_until};

const COMMITTED: &str = "[check.test]\npreset = \"test\"\ninput = [\"*.rs\", \"Cargo.*\"]\nstage = \"commit\"\ntimeout = \"20s\"\n";
const GATED: &str = r#"use std::fs;
use std::io::Write;
use std::path::PathBuf;

#[test]
fn gated() {
	let top = PathBuf::from(std::env::var_os("HOME").unwrap());
	let log = top.join("gated.log");
	let mut file = fs::File::options().append(true).create(true).open(&log).unwrap();
	writeln!(file, "{pid}", pid = std::process::id()).unwrap();
	let limit: usize = fs::read_to_string(top.join("gate.count")).unwrap().parse().unwrap();
	if fs::read_to_string(&log).unwrap().lines().count() <= limit {
		fs::write(top.join("started"), "go\n").unwrap();
		drop(fs::read(top.join("gate")).unwrap());
	}
}
"#;
const IN_TURN: [&str; 6] = ["run", "full", "--jobs", "1", "--timeout", "20000"];
const LATE: &str = "#[test]\nfn late() {\n\tlet top = std::path::PathBuf::from(std::env::var_os(\"HOME\").unwrap());\n\tstd::fs::write(top.join(\"late.log\"), \"run\\n\").unwrap();\n\tdrop(std::fs::read(top.join(\"late\")).unwrap());\n}\n";
const PATIENT: [&str; 4] = ["run", "full", "--timeout", "20000"];
const TEST: &str = "preset = [\"test\"]\n";

fn gated_project(setting: &str) -> Project {
	let project = cargo_project(setting);
	drop(project.fifo("started"));
	drop(project.fifo("gate"));
	fs::write(project.path("gate.count"), "0").unwrap();
	project.write(".gitignore", "target\n.venv\n");
	project.write(".venv/pyvenv.cfg", "");
	project.write(".venv/bin/python", "");
	project.write(RECORD, "1\n");
	project.write("tests/gated.rs", GATED);
	project.commit("environment");
	project
}

fn assert_judged_again(project: &Project, argument_list: &[&str], code: i32) {
	let known = project.line_count(LOG);
	let captured = project.check(argument_list);
	assert_eq!(captured.code, Some(code), "{captured:?}");
	assert_eq!(
		project.line_count(LOG),
		known.saturating_add(1),
		"{captured:?}"
	);
}

fn assert_installing_binary_runs_again(library: &str) {
	let project = gated_project(COMMITTED);
	let folder = project.path(library).join("lib/python3.13/site-packages");
	fs::create_dir_all(&folder).unwrap();
	let installed = folder.join("own.pth");
	project.write(
		"tests/gated.rs",
		&format!(
			"{GATED}\n#[test]\nfn installs() {{\n\tstd::fs::write(\"{path}\", \"other\\n\").unwrap();\n}}\n",
			path = installed.display()
		),
	);
	project.git(&["add", "--all"]);
	project.write("src/lib.rs", "");
	let shown = project.shown(&HOOK);
	assert!(shown.contains("from the copy of the commit"), "{shown}");

	fs::remove_file(&installed).unwrap();
	assert_judged_again(&project, &HOOK, 1_i32);
	assert!(installed.is_file());
}

#[test]
fn binary_that_passed_with_other_packages_runs_again() {
	let project = gated_project(TEST);
	let captured = when_changed(&project, &PATIENT, 1, &|_| project.write(RECORD, "2\n"));
	assert_eq!(captured.code, Some(0_i32), "{captured:?}");
	assert!(
		project.masked(&captured).contains(NOT_COMPARED),
		"{captured:?}"
	);

	project.write(RECORD, "1\n");
	assert_judged_again(&project, &PATIENT, 0_i32);
}

#[test]
fn binary_that_changed_the_environment_from_its_copy_runs_again() {
	assert_installing_binary_runs_again("work/.venv");
}

#[test]
fn binary_that_changed_the_library_of_the_user_from_its_copy_runs_again() {
	assert_installing_binary_runs_again(".local");
}

#[test]
fn binary_of_a_stopped_run_with_other_packages_runs_again() {
	let project = gated_project(TEST);
	project.write("tests/late.rs", LATE);
	project.commit("late");
	let late = project.fifo("late");
	fs::write(project.path("gate.count"), "1").unwrap();
	let run = Started::new(&project, "run", &IN_TURN);
	drop(fs::read(project.path("started")).unwrap());
	project.write(RECORD, "2\n");
	fs::write(project.path("gate"), "go\n").unwrap();
	wait_until(&|| project.line_count("late.log") == 1);
	run.signal(&project, "-INT");
	assert!(!run.end().passed());

	project.write(RECORD, "1\n");
	fs::remove_file(&late).unwrap();
	fs::write(late, "").unwrap();
	assert_judged_again(&project, &PATIENT, 0_i32);
}

#[test]
fn binary_beside_packages_that_cannot_be_compared_runs_again() {
	let mut project = gated_project(TEST);
	fs::remove_dir_all(project.root().join(".venv")).unwrap();
	project.tool("python3", "exit 0");
	fs::create_dir_all(project.path("shims")).unwrap();
	fs::rename(project.path("bin/python3"), project.path("shims/python3")).unwrap();
	let search_path = env::join_paths(
		[project.path("shims"), project.path("bin")]
			.into_iter()
			.chain(env::split_paths(&env::var_os("PATH").unwrap())),
	)
	.unwrap();
	project.set("PATH", search_path);
	assert_eq!(project.code(&PATIENT), 0_i32);
	assert_judged_again(&project, &PATIENT, 0_i32);
}
