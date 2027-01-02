use std::fs;
use std::os::unix::fs::symlink;

use crate::project::Project;

const SETTING: &str = "preset = [\"link\"]\n";

fn told_list(project: &Project, argument_list: &[&str]) -> Vec<&'static str> {
	let shown = project.shown(argument_list);
	[
		"out", "up", "chain", "inner", "store", "lost", "away", "slash",
	]
	.into_iter()
	.filter(|name| shown.contains(&format!("error: {name}:")))
	.collect()
}

#[test]
fn a_link_out_of_the_repository_has_1_verdict_in_every_view() {
	let project = Project::new(SETTING);
	fs::create_dir_all(project.path("outside")).unwrap();
	fs::write(project.path("outside/file"), "a\n").unwrap();
	for (target, name) in [
		("../outside/file", "out"),
		("..", "up"),
		("out", "chain"),
		("../outside", "folder"),
		("folder/file", "inner"),
		(".git/HEAD", "store"),
		("folder/gone", "lost"),
		("../gone", "away"),
		("../outside/file/", "slash"),
		("../outside/", "ending"),
	] {
		symlink(target, project.root().join(name)).unwrap();
	}
	project.git(&["add", "."]);
	let expected = ["lost", "away", "slash"];
	assert_eq!(told_list(&project, &["run", "--stage", "commit"]), expected);
	assert_eq!(
		told_list(&project, &["run", "staged", "--stage", "commit"]),
		expected
	);
	project.commit("links");
	assert_eq!(
		told_list(
			&project,
			&["run", "--commit", "HEAD", "full", "--stage", "commit"]
		),
		expected
	);
}
