use trace::{Access, TestCall, Trace};

use crate::project::Project;

const MAKE_TOOL: &str = "echo 'int main(void) { return 0; }' >tool.c; cc -o tool tool.c; rm tool.c";

fn assert_tool_is_read(project: &Project, trace: &Trace, script: &str) {
	let access = trace.access_map.get(&project.path("tool"));
	assert_eq!(access, Some(&Access::Read), "{script}");
	let recorded = project.recorded(trace);
	project.write("tool", "#!/bin/false\n");
	assert_eq!(
		project.difference(&recorded).as_deref(),
		Some("tool"),
		"{script}"
	);
}

#[test]
fn interpreter_of_a_script_that_is_gone_is_read() {
	for script in [
		"printf '#!%s/tool\\n' \"$PWD\" >made; chmod +x made; ./made; rm made",
		"printf '#!./tool\\n' >made; chmod +x made; ./made; rm made",
		"printf '#!%s/tool\\n' \"$PWD\" >one; printf '#!%s/one\\n' \"$PWD\" >two; chmod +x one two; ./two; rm one two",
	] {
		let project = Project::with_supervisor();
		assert!(project.passes(MAKE_TOOL));
		let trace = project.trace(&["-c", script]);
		assert_tool_is_read(&project, &trace, script);
	}
}

#[test]
fn interpreter_of_an_ignored_script_is_read() {
	let project = Project::with_supervisor();
	assert!(project.passes(MAKE_TOOL));
	assert!(project.passes(
		"mkdir -p ignored; printf '#!%s/tool\\n' \"$PWD\" >ignored/made; chmod +x ignored/made"
	));
	let trace = project.trace(&["-c", "ignored/made"]);
	assert_tool_is_read(&project, &trace, "ignored");
}

#[test]
fn missing_interpreter_is_absent() {
	let project = Project::with_supervisor();
	let script = "printf '#!%s/tool\\n' \"$PWD\" >made; chmod +x made; ! ./made; rm made";
	let trace = project.trace(&["-c", script]);
	let access = trace.access_map.get(&project.path("tool"));
	assert_eq!(access, Some(&Access::Absent));
}

#[test]
fn loader_of_a_program_the_run_made_is_read() {
	let project = Project::with_supervisor();
	let script = "echo 'int main(void) { return 0; }' >made.c; cc -Wl,--dynamic-linker=\"$PWD/loader\" -o made made.c; ./made; rm made";
	assert!(project.passes(
		"cp \"$(readlink -f \"$(ldd \"$BASH\" | awk '/ld-linux/ { print $1 }')\")\" loader"
	));
	let trace = project.trace(&["-c", script]);
	let access = trace.access_map.get(&project.path("loader"));
	assert_eq!(access, Some(&Access::Read));
}

#[test]
fn words_of_a_started_test_runner_are_told() {
	let project = Project::with_supervisor();
	let script = "printf '#!%s\\n' \"$BASH\" >pytest; chmod +x pytest; PYTEST_ADDOPTS='-q --sw' ./pytest --lf 'a b'; cp pytest other; ./other --lf; rm pytest other";
	let trace = project.trace(&["-c", script]);
	assert_eq!(
		trace.test_call_list,
		[TestCall {
			added_option: Some("-q --sw".to_owned()),
			word_list: ["./pytest", "--lf", "a b"].map(str::to_owned).to_vec(),
		}]
	);
}

#[test]
fn words_of_a_script_that_python_reads_are_told() {
	let project = Project::with_supervisor();
	let script = "ln -s \"$BASH\" python3; printf '#!%s/python3\\n' \"$PWD\" >run; chmod +x run; ./run -q --lf; rm run python3";
	let trace = project.trace(&["-c", script]);
	assert_eq!(
		trace.test_call_list,
		[TestCall {
			added_option: None,
			word_list: ["./run", "-q", "--lf"].map(str::to_owned).to_vec(),
		}]
	);
}
