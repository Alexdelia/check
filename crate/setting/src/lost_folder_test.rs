use crate::FILE_NAME;
use crate::test_support::folder_preset::{folder_check, folder_project};
use crate::test_support::sample_load::load_repository;

fn folder_list(setting: &str, file_list: &[(&str, &str)]) -> Vec<String> {
	folder_check(setting, file_list)
		.unwrap()
		.folder_set
		.iter()
		.map(|folder| folder.display().to_string())
		.collect()
}

#[test]
fn excluded_marker_file_keeps_its_folder() {
	let file_list = [("one/app.lock", ""), ("two/app.lock", "")];
	let own = "[check.a]\ncommand = [\"a\"]\nmarker = \"app.lock\"\n";
	for setting in [
		format!("exclude = [\"*.lock\"]\n{own}"),
		format!("exclude = [\"one/app.lock\"]\n{own}"),
		format!("{own}exclude = [\"*.lock\", {{ regex = 'lock$' }}]\n"),
	] {
		assert_eq!(
			folder_list(&setting, &file_list),
			["one", "two"],
			"{setting}"
		);
	}
	for pattern in [
		"\"one/\"",
		"\"one\"",
		"\"one/*\"",
		"\"one/**\"",
		"{ regex = '^one/' }",
	] {
		for setting in [
			format!("exclude = [{pattern}]\n{own}"),
			format!("{own}exclude = [{pattern}]\n"),
		] {
			assert_eq!(folder_list(&setting, &file_list), ["two"], "{setting}");
		}
	}
}

#[test]
fn exclude_that_takes_every_outermost_folder_is_told() {
	let told = |place: &str| {
		format!(
			"{place}: check.solve: 'exclude' takes away every folder with solve.ini, pyproject.toml, setup.cfg: nothing is judged"
		)
	};
	for (setting, expected) in [
		(
			"[check.solve]\nexclude = [\"one/\", \"two/\"]\n",
			told("check.toml:2"),
		),
		(
			"exclude = [\"one/\", \"two/\"]\n[check.solve]\n",
			told("check.toml:1"),
		),
	] {
		let file_list = [
			("one/solve.ini", ""),
			("one/a.py", ""),
			("sample/solve.ini", ""),
			("two/solve.ini", ""),
		];
		let project = folder_project(setting, &file_list).unwrap();
		assert_eq!(project.warning_list, [expected], "{setting}");
	}
}

#[test]
fn exclude_that_takes_every_folder_is_told() {
	let own = "[check.a]\ncommand = [\"a\"]\nmarker = \"app.lock\"\n";
	for (setting, file_list, expected) in [
		(
			format!("{own}exclude = [\"one/\"]\n"),
			&[("one/app.lock", "")][..],
			Some(
				"check.toml:4: check.a: 'exclude' takes away every folder with app.lock: nothing is judged",
			),
		),
		(
			format!("exclude = [\"one/\"]\n{own}"),
			&[("one/app.lock", "")],
			Some(
				"check.toml:1: check.a: 'exclude' takes away every folder with app.lock: nothing is judged",
			),
		),
		(
			format!("exclude = [\"one/\"]\n{own}"),
			&[("one/app.lock", ""), ("two/app.lock", "")],
			None,
		),
		(
			format!("exclude = [\"one/\"]\n{own}"),
			&[("one/a", "")],
			None,
		),
	] {
		let list = [&[(FILE_NAME, setting.as_str())], file_list].concat();
		let warning_list = load_repository(&list).unwrap().warning_list;
		assert_eq!(
			warning_list,
			expected.map(str::to_owned).into_iter().collect::<Vec<_>>(),
			"{setting}"
		);
	}
}
