use capture::{Call, Capture as _, System};

use crate::project::Project;

const LARGEST_ARGUMENT: usize = 128 * 1024;

#[test]
fn start_refused_by_the_system_is_no_missing_program() {
	let word = "x".repeat(LARGEST_ARGUMENT);
	let project = Project::new(&format!(
		"[check.a]\ncommand = [\"true\", \"{word}\"]\ninput = [\"**\"]\n"
	));

	let shown = project.shown(&["run", "full"]);
	let told = shown.replace(&word, "WORD");

	assert!(told.contains("Argument list too long"), "{told}");
	assert!(
		told.contains("cannot start true: the system refused"),
		"{told}"
	);
	assert!(!told.contains("to the dev shell"), "{told}");
	assert!(!told.contains("install true"), "{told}");
	assert!(told.ends_with("exit Some(71)\n"), "{told}");
}

#[test]
fn run_without_a_thread_to_spare_never_panics() {
	let project = Project::new("preset = [\"final-newline\"]\n");
	project.write("a.txt", "good\n");
	let engine = project.call(&["run", "full"]);
	let call = engine.env_list().iter().fold(
		Call::new("bash", project.root()).env_clear(),
		|known, entry| known.env(&entry.name, entry.value.clone().unwrap_or_default()),
	);

	let captured = System
		.run(
			&call
				.argument_list(["-c", "ulimit -u 1; exec \"$@\"", "bash"])
				.argument_list(engine.argv()),
		)
		.unwrap();

	assert_ne!(captured.code, Some(101_i32));
	assert!(
		!captured.error_text().contains("panicked"),
		"{error}",
		error = captured.error_text()
	);
}
