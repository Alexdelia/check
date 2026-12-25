use crate::project::{Ended, Project, ended};

fn completed(project: &Project, word_list: &[&str]) -> Ended {
	let index = word_list.len().saturating_sub(1).to_string();
	ended(
		project
			.command(&project.root())
			.args([&["--"], word_list].concat())
			.env("COMPLETE", "bash")
			.env("_CLAP_IFS", "\n")
			.env("_CLAP_COMPLETE_INDEX", index)
			.env("_CLAP_COMPLETE_COMP_TYPE", "9")
			.env("_CLAP_COMPLETE_SPACE", "true"),
	)
}

#[test]
fn the_names_of_the_checks_are_offered() {
	let project = Project::sample();
	for word_list in [
		["check", "wo"].as_slice(),
		&["check", "--skip", "wo"],
		&["check", "audit", "wo"],
	] {
		let found = completed(&project, word_list);
		assert_eq!(found.output.trim(), "word", "{word_list:?}: {found:?}");
	}
}

#[test]
fn a_broken_setting_file_offers_nothing_and_says_nothing() {
	let project = Project::new(&[("check.toml", "preset = [")]);
	let found = completed(&project, &["check", "wo"]);
	assert_eq!(found.output.trim(), "", "{found:?}");
	assert_eq!(found.error, "", "{found:?}");
}
