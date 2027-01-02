use std::fs;

use crate::gate::FULL;
use crate::project::Project;

fn run_count(project: &Project) -> usize {
	drop(project.shown(&FULL));
	project.line_count("tool.log")
}

#[test]
fn package_added_to_an_environment_below_the_cache_folder_is_seen() {
	let mut project = Project::new("[check.a]\ncommand = [\"tool\"]\n");
	let library = project.path("user-cache/poetry/one/lib/site-packages");
	project.set("XDG_CACHE_HOME", project.path("user-cache"));
	project.tool(
		"tool",
		&format!(
			"echo run >>\"$top/tool.log\"; cd {library}; echo *; mkdir -p __pycache__; echo \"$EPOCHREALTIME\" >__pycache__/a.pyc",
			library = library.display()
		),
	);
	fs::create_dir_all(library.join("x.dist-info")).unwrap();
	fs::write(project.path("user-cache/poetry/one/pyvenv.cfg"), "").unwrap();
	assert_eq!(run_count(&project), 1);
	assert_eq!(run_count(&project), 1);

	fs::create_dir_all(library.join("y.dist-info")).unwrap();
	assert_eq!(run_count(&project), 2);
	assert_eq!(run_count(&project), 2);
}
