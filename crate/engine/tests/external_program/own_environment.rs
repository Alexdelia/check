use std::fs;

use crate::gate::FULL;
use crate::project::Project;

const TEST_CACHE: &str = "
mkdir -p own/v
[ -e own/CACHEDIR.TAG ] || echo '# This file is a cache directory tag created by pytest.' >own/CACHEDIR.TAG
if [ -e own/v/id ]; then read -r _ <own/v/id; fi
echo \"$EPOCHREALTIME\" >own/v/id
";
const TEST_ENVIRONMENT: &str = "
site=.tox/py/site
if [ ! -e .tox/py/pyvenv.cfg ]; then
	mkdir -p $site/one.dist-info
	echo made >.tox/py/pyvenv.cfg
fi
for found in $site/*; do :; done
mkdir -p .tox/py/log
echo \"$EPOCHREALTIME\" >.tox/py/log/1
";

fn project(ignored: &str, body: &str) -> Project {
	let project = Project::new("[check.a]\ncommand = [\"tool\"]\n");
	project.tool(
		"tool",
		&format!("echo run >>\"$top/tool.log\"\nread -r _ <a.json\n{body}"),
	);
	project.write(".gitignore", ignored);
	project.write("a.json", "1\n");
	project.commit("files");
	project
}

fn run_count(project: &Project) -> usize {
	let captured = project.check(&FULL);
	assert_eq!(
		captured.code,
		Some(0_i32),
		"{text}",
		text = captured.error_text()
	);
	project.line_count("tool.log")
}

#[test]
fn test_cache_with_a_name_of_its_own_costs_no_run() {
	let project = project("own/\n", TEST_CACHE);
	for turn in 1..=3 {
		project.write("a.json", &format!("{turn}{turn}\n"));
		for _ in 1..=2_u8 {
			assert_eq!(run_count(&project), turn);
		}
	}
}

#[test]
fn package_that_appears_in_an_environment_the_run_made_counts() {
	let project = project(".tox/\n", TEST_ENVIRONMENT);
	assert_eq!(run_count(&project), 1);
	assert_eq!(run_count(&project), 1);
	let other = project.root().join(".tox/py/site/two.dist-info");
	fs::create_dir(&other).unwrap();
	assert_eq!(run_count(&project), 2);
	assert_eq!(run_count(&project), 2);
	fs::remove_dir(&other).unwrap();
	assert_eq!(run_count(&project), 2);
}
