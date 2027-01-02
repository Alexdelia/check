use std::fs;

use tempfile::TempDir;

use crate::cargo_project::cargo_project;
use crate::project::Project;
use crate::started::{Started, wait_until};

const CLIMBING: &str = "echo run >>\"$top/tool.log\"; folder=$PWD; while test -n \"$folder\"; do if test -e \"$folder/typos.toml\"; then ! grep --quiet --file \"$folder/typos.toml\" a.txt || { echo found; exit 2; }; fi; folder=${folder%/*}; done";
const COMMIT: [&str; 6] = ["run", "full", "--jobs", "1", "--commit", "HEAD"];
const FULL: [&str; 2] = ["run", "full"];
const NAMED: &str = "[check.a]\ncommand = [\"denied\", \"../deny\"]\ninput = [\"*.txt\"]\n";
const PATIENT: [&str; 4] = ["run", "full", "--timeout", "20000"];
const PATIENT_COMMIT: [&str; 6] = ["run", "full", "--timeout", "20000", "--commit", "HEAD"];
const PRESET: &str = "[check.typos]\n";
const READING: &str = "echo run >>\"$top/tool.log\"; test ! -e \"$1\" || ! grep --quiet --file \"$1\" a.txt || { echo found; exit 1; }";

fn committed(setting: &str, tool: (&str, &str)) -> Project {
	let project = Project::new(setting);
	project.tool(tool.0, tool.1);
	project.write("a.txt", "foo\n");
	project.commit("text");
	project.write("a.txt", "dirty\n");
	project
}

fn assert_judged_and_stored(project: &Project, above: &str) {
	fs::write(project.path(above), "foo\n").unwrap();
	assert_ne!(project.code(&COMMIT), 0_i32);
	fs::write(project.path(above), "bar\n").unwrap();
	let shown = project.shown(&COMMIT);
	assert!(shown.ends_with("exit Some(0)\n"), "{shown}");
	assert!(!shown.contains("warning"), "{shown}");
	let known = project.line_count("tool.log");
	assert_eq!(project.code(&COMMIT), 0_i32);
	assert_eq!(project.line_count("tool.log"), known);
}

fn assert_never_stored(project: &Project, told: &str) {
	for _ in 0..2_u8 {
		let known = project.line_count("tool.log");
		let shown = project.shown(&COMMIT);
		assert!(shown.contains(told), "{shown}");
		assert!(!shown.contains("keeps changing"), "{shown}");
		assert!(project.line_count("tool.log") > known, "{shown}");
	}
}

#[test]
fn configuration_above_the_repository_counts_for_the_commit() {
	let mut project = committed(PRESET, ("typos", CLIMBING));
	let cache = TempDir::new().unwrap();
	project.set("CHECK_CACHE_DIR", cache.path());
	assert_judged_and_stored(&project, "typos.toml");
}

#[test]
fn configuration_above_the_cache_alone_is_seen_by_the_copy_of_a_commit() {
	let mut project = committed(PRESET, ("typos", CLIMBING));
	let above = TempDir::new().unwrap();
	project.set("CHECK_CACHE_DIR", above.path().join("cache"));
	fs::write(above.path().join("typos.toml"), "foo\n").unwrap();

	assert_never_stored(&project, "its copy of the files sees ");
	project.write("a.txt", "foo\n");

	assert_eq!(project.code(&FULL), 0_i32);
}

#[test]
fn configuration_above_both_counts_for_the_commit_and_is_stored() {
	let project = committed(PRESET, ("typos", CLIMBING));
	fs::write(project.path("typos.toml"), "bar\n").unwrap();

	for _ in 0..2_u8 {
		let shown = project.shown(&COMMIT);
		assert!(shown.ends_with("exit Some(0)\n"), "{shown}");
		assert!(!shown.contains("warning"), "{shown}");
		assert_eq!(project.line_count("tool.log"), 1, "{shown}");
	}
}

#[test]
fn file_named_beside_the_repository_counts_for_the_commit() {
	assert_judged_and_stored(&committed(NAMED, ("denied", READING)), "deny");
}

#[test]
fn binary_from_a_copy_is_built_with_the_configuration_above_the_repository() {
	let mut project = cargo_project("preset = [\"test\"]\n");
	let elsewhere = TempDir::new().unwrap();
	project.set("CHECK_CACHE_DIR", elsewhere.path().join("cache"));
	project.set("HOME", elsewhere.path());
	fs::create_dir_all(project.path(".cargo")).unwrap();
	fs::write(
		project.path(".cargo/config.toml"),
		"[env]\nTOLD = \"wrong\"\n",
	)
	.unwrap();
	project.write(
		"tests/sample.rs",
		"#[test]\nfn is_not_told() {\n\tassert_eq!(std::env::var_os(\"TOLD\"), None);\n}\n",
	);
	project.commit("told");
	project.write("src/lib.rs", "");

	assert_eq!(project.code(&PATIENT_COMMIT), 1_i32);
	project.git(&["checkout", "--quiet", "--", "src/lib.rs"]);
	assert_eq!(project.code(&PATIENT), 1_i32);
}

#[test]
fn run_that_waited_for_a_blind_copy_judges_itself() {
	let mut project = committed(
		PRESET,
		(
			"typos",
			&format!(
				"if mkdir \"$top/first\"; then echo go >\"$top/started\"; read -r _ <\"$top/gate\"; fi 2>/dev/null; {CLIMBING}"
			),
		),
	);
	let above = TempDir::new().unwrap();
	project.set("CHECK_CACHE_DIR", above.path().join("cache"));
	fs::write(above.path().join("typos.toml"), "foo\n").unwrap();
	drop(project.fifo("started"));
	drop(project.fifo("gate"));
	let blind = Started::new(&project, "blind", &COMMIT);
	drop(fs::read(project.path("started")).unwrap());
	project.write("a.txt", "foo\n");
	let waiting = Started::new(&project, "waiting", &FULL);
	wait_until(&|| waiting.is_waiting(&project));
	fs::write(project.path("gate"), "go\n").unwrap();

	assert_eq!(blind.end().code, Some(1_i32));
	assert_eq!(waiting.end().code, Some(0_i32));
}
