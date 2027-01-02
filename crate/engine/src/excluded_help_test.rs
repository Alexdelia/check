use std::path::{Path, PathBuf};

use finding::Finding;
use setting::{FILE_NAME, Project, load};
use verdict::Failure;

use crate::check_end::CheckEnd;
use crate::excluded_help::excluded_help;

const FOLDER: &str = "command = [\"a\"]\nmarker = \"app.toml\"\n";

fn is_told(setting: &str, path_list: &[Option<&str>]) -> bool {
	let mut project = loaded(setting);
	project.check_list[0].folder_set = [PathBuf::from("gen")].into();
	let end = CheckEnd::judged(&[Failure {
		finding_list: path_list
			.iter()
			.map(|path| Finding {
				path: path.map(PathBuf::from),
				..Finding::error("bad")
			})
			.collect(),
		..Failure::default()
	}]);
	excluded_help(&project.exclude, &project.check_list[0], &end).is_some()
}

fn loaded(setting: &str) -> Project {
	load(Path::new(FILE_NAME), &|path| {
		Ok((path == Path::new(FILE_NAME)).then(|| setting.to_owned()))
	})
	.unwrap()
}

#[test]
fn help_is_for_findings_that_all_lie_in_excluded_files() {
	let setting =
		format!("exclude = [\"old/\"]\n[check.a]\n{FOLDER}exclude = [\"gen\", \"!gen/lib/\"]\n");
	for (path_list, expected) in [
		(&[Some("gen/a")][..], true),
		(&[Some("gen/a"), Some("old/b c")], true),
		(&[Some("gen/a"), Some("src/b")], false),
		(&[Some("gen/a"), None], false),
		(&[], false),
		(&[Some("gen")], false),
	] {
		assert_eq!(is_told(&setting, path_list), expected, "{path_list:?}");
	}
}

#[test]
fn help_is_for_every_command_that_is_not_run_file_by_file() {
	for (text, expected) in [
		(FOLDER, true),
		("command = [\"a\"]\n", true),
		("command = [\"a\"]\nfile = [\"*\"]\ninput = []\n", false),
		("preset = \"test\"\n", false),
	] {
		let setting = format!("exclude = [\"gen/\"]\n[check.a]\n{text}");
		assert_eq!(is_told(&setting, &[Some("gen/a")]), expected, "{text}");
	}
}

#[test]
fn broken_check_has_no_help_about_its_findings() {
	let project = loaded(&format!("exclude = [\"gen/\"]\n[check.a]\n{FOLDER}"));
	let end = CheckEnd {
		finding_list: vec![Finding::error("bad").at(Path::new("gen/a"))],
		..CheckEnd::broken("timed out".to_owned())
	};
	assert_eq!(
		excluded_help(&project.exclude, &project.check_list[0], &end),
		None
	);
}
