use crate::project::Project;

const PROGRAM: &str = "trap '' TERM; echo $$ >traced; exec sleep 60";

const INTERRUPT: &str = r#"
set -m
"$@" &
group=$!
until [ -s traced ]; do sleep 0.01; done
kill -TERM -- "-$group"
wait "$group"
code=$?
read -r traced <traced
while kill -0 "$traced" 2>/dev/null; do sleep 0.01; done
exit "$code"
"#;

const STOPPED_BY_TERM: i32 = 143;

#[test]
fn stop_signal_ends_the_tracer_and_a_program_that_ignores_it() {
	let Some(project) = Project::with_tracer() else {
		return;
	};
	let argument_list = project.tracer_argument_list();
	let mut line = vec!["-c", INTERRUPT, "shell", project.tracer().to_str().unwrap()];
	line.extend(
		argument_list
			.iter()
			.map(|argument| argument.to_str().unwrap()),
	);
	line.extend([project.shell().to_str().unwrap(), "-c", PROGRAM]);
	assert_eq!(project.run_shell(&line).code, Some(STOPPED_BY_TERM));
}
