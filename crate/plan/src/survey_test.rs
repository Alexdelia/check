use std::path::Path;

use setting::FileRule;

use crate::survey::{Survey, UnitEntry};
use crate::test_support::bench::Bench;

const FILE_LIST: [(&str, &str); 9] = [
	("a/web/e.ts", ""),
	("web-a/x.ts", ""),
	("web.ts", ""),
	("web/a.ts", ""),
	("web/a.txt", ""),
	("web/src/b.ts", ""),
	("web0/c.ts", ""),
	("webb/d.ts", ""),
	("x.ts", ""),
];
const SETTING: &str = "[check.a]\ncommand = [\"x\"]\n";

fn rule(include: &[&str]) -> FileRule {
	let owned: Vec<String> = include.iter().map(|&text| text.to_owned()).collect();
	FileRule::new(&owned, &[]).unwrap()
}

#[test]
fn slice_of_a_folder_holds_every_file_a_rule_selects() {
	let workspace = Bench::new(SETTING, &FILE_LIST).workspace();
	let survey = Survey::new(workspace.view(), &workspace.project.exclude);
	for include in [
		&["/web/"][..],
		&["web/**/*.ts"],
		&["/web/src/*.ts", "/web/*.ts"],
		&["/web/src/b.ts"],
		&["/web/", "!web/src"],
		&["/gone/"],
		&["web/"],
		&["*.ts"],
	] {
		let rule = rule(include);
		let selected: Vec<usize> = survey
			.file_list
			.iter()
			.enumerate()
			.filter(|(_, file)| rule.selects_kept(file.path))
			.map(|(position, _)| position)
			.collect();

		assert_eq!(survey.input_list(&rule), selected, "{include:?}");
		assert_eq!(
			survey.unit_file_list(&rule, UnitEntry::Regular),
			selected,
			"{include:?}"
		);
	}
}

#[test]
fn rule_of_a_folder_looks_at_its_files_only() {
	let workspace = Bench::new(SETTING, &FILE_LIST).workspace();
	let survey = Survey::new(workspace.view(), &workspace.project.exclude);
	let seen = |include: &[&str]| -> Vec<&Path> {
		survey
			.inside(&rule(include))
			.map(|(_, file)| file.path)
			.collect()
	};

	assert_eq!(
		seen(&["/web/"]),
		[
			Path::new("web/a.ts"),
			Path::new("web/a.txt"),
			Path::new("web/src/b.ts")
		]
	);
	assert_eq!(seen(&["/web/src/*.ts"]), [Path::new("web/src/b.ts")]);
	assert_eq!(seen(&["/gone/"]).len(), 0);
	assert_eq!(seen(&["*.ts"]).len(), survey.file_list.len());
}
