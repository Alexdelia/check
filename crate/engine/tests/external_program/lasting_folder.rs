use std::collections::BTreeSet;
use std::fs;

use crate::gate::FORCE;
use crate::project::Project;
use crate::started::Started;

const SETTING: &str = "[check.a]\ncommand = [\"tool\"]\n";

fn told_folder_list(project: &Project) -> Vec<String> {
	fs::read_to_string(project.path("folder.log"))
		.unwrap()
		.lines()
		.map(str::to_owned)
		.collect()
}

#[test]
fn each_run_of_a_check_has_the_same_temporary_folder() {
	let project = Project::new(SETTING);
	project.tool(
		"tool",
		"printf '%s %s\\n' \"$TMPDIR\" \"$(echo \"$TMPDIR\"/*)\" >>\"$top/folder.log\"\n: >\"$TMPDIR/left\"",
	);
	for _ in 0_i32..2_i32 {
		assert_eq!(project.code(&FORCE), 0_i32);
	}
	let folder_list = told_folder_list(&project);
	assert_eq!(folder_list.len(), 2);
	assert_eq!(folder_list[0], folder_list[1]);
	assert!(folder_list[0].ends_with("/tmp/*"), "{folder_list:?}");
}

#[test]
fn runs_at_the_same_time_have_2_temporary_folders() {
	let project = Project::new(&format!("{SETTING}input = [\"b\"]\n"));
	project.tool(
		"tool",
		"echo \"$TMPDIR\" >>\"$top/folder.log\"\necho go >\"$top/started\"\nread -r _ <\"$top/gate\"",
	);
	drop(project.fifo("started"));
	drop(project.fifo("gate"));
	let first = Started::new(&project, "first", &FORCE);
	drop(fs::read(project.path("started")).unwrap());
	project.write("b", "other\n");
	let second = Started::new(&project, "second", &FORCE);
	drop(fs::read(project.path("started")).unwrap());
	let folder_set: BTreeSet<String> = told_folder_list(&project).into_iter().collect();
	assert_eq!(folder_set.len(), 2, "{folder_set:?}");
	for _ in 0_i32..2_i32 {
		fs::write(project.path("gate"), "go\n").unwrap();
	}
	drop(first.end());
	drop(second.end());
}
