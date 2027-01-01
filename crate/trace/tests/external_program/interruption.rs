use std::fs;

use trace::{Trace, tracer_argument_list};

use crate::project::Project;

const PROGRAM: &str = "trap '' TERM; echo $$ >traced; exec sleep 60";

const INTERRUPT: &str = r#"
set -m
signal=$1
shift
"$@" &
group=$!
until [ -s traced ] || ((SECONDS >= 30)); do sleep 0.01; done
kill "-$signal" -- "-$group"
wait "$group"
code=$?
read -r traced <traced
while kill -0 "$traced" 2>/dev/null; do
	((SECONDS < 30)) || exit 1
	sleep 0.01
done
exit "$code"
"#;

const KILLED: i32 = 137;
const STOPPED_BY_TERM: i32 = 143;

fn assert_code_after(project: &Project, signal: &str, code: i32) {
	let argument_list = project.tracer_argument_list();
	let mut line = vec![
		"-c",
		INTERRUPT,
		"shell",
		signal,
		project.tracer().to_str().unwrap(),
	];
	line.extend(
		argument_list
			.iter()
			.map(|argument| argument.to_str().unwrap()),
	);
	line.extend([project.shell().to_str().unwrap(), "-c", PROGRAM]);
	assert_eq!(project.run_shell(&line).code, Some(code));
}

#[test]
fn stop_signal_ends_the_tracer_and_a_program_that_ignores_it() {
	let project = Project::with_tracer();
	assert_code_after(&project, "TERM", STOPPED_BY_TERM);
}

#[test]
fn trace_of_a_run_killed_half_way_is_unusable() {
	for (signal, code) in [("TERM", STOPPED_BY_TERM), ("KILL", KILLED)] {
		let project = Project::with_tracer();
		assert_code_after(&project, signal, code);
		let error = project.read_trace().unwrap_err().to_string();
		assert!(error.starts_with("trace not usable: "), "{error}");
	}
}

#[test]
fn program_killed_by_a_signal_has_a_whole_trace() {
	let project = Project::with_tracer();
	assert!(!project.traced(&["-c", ": <a; kill -9 $$"]).passed());
	assert!(
		project
			.read_trace()
			.unwrap()
			.access_map
			.contains_key(&project.path("a"))
	);
}

#[test]
fn refused_tracing_is_never_an_empty_record() {
	let project = Project::with_tracer();
	let inner = project.path("home/inner");
	let argument_list = tracer_argument_list(&inner);
	let mut line = vec!["-c", "\"$@\"; exit 0", "shell"];
	line.push(project.tracer().to_str().unwrap());
	line.extend(
		argument_list
			.iter()
			.map(|argument| argument.to_str().unwrap()),
	);
	line.extend([project.shell().to_str().unwrap(), "-c", ":"]);
	assert!(project.traced(&line).passed());
	let text = fs::read(&inner).unwrap_or_default();
	let error = Trace::read(text.as_slice(), &inner).unwrap_err();
	assert_eq!(
		error.to_string(),
		"trace not usable: no call was recorded, is tracing allowed here?"
	);
}
