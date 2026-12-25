use std::fs;
use std::path::PathBuf;
use std::process;

use crate::draft::{has_other_name, sweep};
use crate::test_support::project::Project;

const NO_PROCESS: u32 = u32::MAX;

#[test]
fn draft_of_a_dead_process_is_removed_and_nothing_else() {
	let own = format!(".check-{process}-abcdef", process = process::id());
	let kept_list = [
		own.as_str(),
		".check-",
		".check--abcdef",
		".check-list",
		".check-12a-abcdef",
		".check-4294967295-note",
		".check-4294967295-my.txt",
		".check-4294967295-abcdef.lua",
		"check-4294967295-abcdef",
		"a.check-4294967295-abcdef",
	];
	let project = Project::new(&kept_list.map(|name| (name, "mine")));
	project.write(format!(".check-{NO_PROCESS}-abcdef"), "draft");
	fs::create_dir_all(project.root().join(format!(".check-{NO_PROCESS}-folded"))).unwrap();

	sweep(project.root());

	let mut expected: Vec<PathBuf> = kept_list.iter().map(PathBuf::from).collect();
	expected.push(format!(".check-{NO_PROCESS}-folded").into());
	expected.sort();
	assert_eq!(project.name_list(""), expected);
}

#[test]
fn held_file_is_removed_only_while_another_name_has_its_content() {
	let linked = format!(".check-{NO_PROCESS}-aaaaaa.held");
	let alone = format!(".check-{NO_PROCESS}-bbbbbb.held");
	let project = Project::new(&[("a.lua", "a\n"), (&alone, "maybe an edit\n")]);
	fs::hard_link(project.root().join("a.lua"), project.root().join(&linked)).unwrap();

	sweep(project.root());

	assert_eq!(
		project.name_list(""),
		[PathBuf::from(&alone), PathBuf::from("a.lua")]
	);
	assert_eq!(project.read(&alone), b"maybe an edit\n");
}

#[test]
fn name_held_by_a_repair_is_no_other_name() {
	let project = Project::new(&[("a.lua", "a\n")]);
	let place = project.root().join("a.lua");
	let has_other = || has_other_name(project.root(), &fs::metadata(&place).unwrap());
	assert!(!has_other());

	fs::hard_link(
		&place,
		project
			.root()
			.join(format!(".check-{NO_PROCESS}-aaaaaa.held")),
	)
	.unwrap();
	assert!(!has_other());

	fs::hard_link(&place, project.root().join("b.lua")).unwrap();
	assert!(has_other());
}
