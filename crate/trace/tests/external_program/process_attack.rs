use std::path::Path;

use trace::{Access, Unseen};

use crate::attack::{Attack, assert_seen};
use crate::project::Project;

const BARE_SOURCE: &str = include_str!("../fixture/bare_probe.c");
const COMPILE: &str = "cc -pthread -o ignored/probe ignored/probe.c && chmod +x ignored/probe";
const COMPILE_BARE: &str = "cc -static -nostdlib -o bare ignored/bare.c";
const COMPILE_SMALL: &str =
	"cc -m32 -static -nostdlib -fno-pie -no-pie -fno-stack-protector -o bare ignored/bare.c";
const MANY: usize = 20_000;
const SOURCE: &str = include_str!("../fixture/probe.c");

fn with_probe(compile: &str) -> Project {
	let project = with_source();
	assert!(project.passes(compile), "{compile}");
	project
}

fn with_source() -> Project {
	let project = Project::with_tracer();
	project.write("ignored/probe.c", SOURCE);
	project.write("ignored/bare.c", BARE_SOURCE);
	project
}

fn assert_bare_is_recorded(project: &Project) {
	project.write("input", "good\n");
	let recorded = project.recorded(&project.trace(&["-c", "./bare"]));
	for name in ["bare", "input"] {
		assert!(recorded.touches(Path::new(name)), "{name}");
	}
}

fn assert_read(project: &Project, script: &str, access: Access) {
	let trace = project.trace(&["-c", script]);
	assert_eq!(trace.unseen_list, [], "{script}");
	let recorded = project.recorded(&trace);
	assert!(
		recorded
			.path_list()
			.any(|entry| entry == (Path::new("folder/input"), access)),
		"{script}"
	);
}

#[test]
fn every_way_to_use_a_file_is_recorded() {
	let project = with_probe(COMPILE);
	project.write("folder/input", "good\n");
	assert!(project.passes("chmod +x folder/input"));
	for (script, access) in [
		("exec ignored/probe open folder/input", Access::Read),
		("exec ignored/probe folder input", Access::Read),
		("exec ignored/probe thread folder/input", Access::Read),
		("exec ignored/probe vfork folder/input", Access::Read),
		("exec ignored/probe map folder/input", Access::Read),
		("exec ignored/probe ring folder/input", Access::Read),
		("exec ignored/probe statx folder/input", Access::Stat),
		("exec ignored/probe access folder/input", Access::Stat),
		("cd folder; exec ../ignored/probe open input", Access::Read),
		(
			"(bash -c 'ignored/probe open folder/input; :'; :)",
			Access::Read,
		),
	] {
		assert_read(&project, script, access);
	}
}

#[test]
fn program_without_a_library_is_recorded() {
	assert_bare_is_recorded(&with_probe(COMPILE_BARE));
}

#[test]
fn program_of_32_bits_is_recorded_where_it_builds_and_runs() {
	let project = with_source();
	if project.passes(COMPILE_SMALL) && project.passes("./bare; test $? -lt 126") {
		assert_bare_is_recorded(&project);
	}
}

#[test]
fn very_many_reads_are_all_recorded() {
	let project = with_probe(COMPILE);
	assert!(project.passes("mkdir many; printf good >good; for at in {00000..19999}; do echo many/$at; done | xargs -n 1000 bash -c 'printf good | tee \"$@\"' tee >/dev/null"));
	let trace = project.trace(&["-c", "exec ignored/probe many"]);
	let count = trace
		.access_map
		.iter()
		.filter(|entry| entry.0.starts_with(project.path("many")) && *entry.1 == Access::Read)
		.count();
	assert_eq!(count, MANY);
}

#[test]
fn script_and_its_interpreter_are_seen() {
	assert_seen(&[
		Attack {
			change: "printf '#!%s\\nexit 1\\n' \"$BASH\" >tool",
			script: "./tool",
			setup: "printf '#!%s\\nexit 0\\n' \"$BASH\" >tool; chmod +x tool",
			touched: "tool",
		},
		Attack {
			change: "printf '#!%s\\nexit 1\\n' \"$BASH\" >shell",
			script: "./tool",
			setup: "printf '#!%s\\nexit 0\\n' \"$BASH\" >shell; printf '#!%s\\n' \"$PWD/shell\" >tool; chmod +x tool shell",
			touched: "shell",
		},
		Attack {
			change: "chmod -x tool",
			script: "./tool",
			setup: "printf '#!%s\\nexit 0\\n' \"$BASH\" >tool; chmod +x tool",
			touched: "tool",
		},
	]);
}

#[test]
fn process_that_outlives_the_command_is_seen() {
	assert_seen(&[Attack {
		change: "echo bad >late",
		script: "(sleep 0.1; grep -q good late && echo good >\"$TMPDIR/answer\") & disown; test ! -e fail && grep -q good late",
		setup: "echo good >late",
		touched: "late",
	}]);
	let project = Project::with_tracer();
	project.write("late", "good\n");
	let script =
		"setsid bash -c 'sleep 0.1; read -r line <late' </dev/null >/dev/null 2>&1 & exit 0";
	let trace = project.trace(&["-c", script]);
	assert_eq!(
		trace.access_map.get(&project.path("late")),
		Some(&Access::Read)
	);
}

#[test]
fn list_of_tracked_files_is_told() {
	let project = Project::with_tracer();
	assert!(project.passes("git init --quiet && touch a.sh && git add a.sh"));
	let trace = project.trace(&["-c", "test \"$(git ls-files | wc -l)\" = 1"]);
	let index = Unseen::Repository(project.path(".git/index"));
	assert!(trace.unseen_list.contains(&index));
}
