use std::collections::BTreeMap;

use crate::remembered_choice;

const CHOICE_LIST: [(&[&str], &str, &str, &str); 15] = [
	(&["pytest", "--lf"], "", "", "--lf"),
	(&["uv", "run", "pytest", "--sw"], "", "", "--sw"),
	(&["pytest", "--sw-skip"], "", "", "--sw-skip"),
	(&["pytest", "--stepwise-skip"], "", "", "--stepwise-skip"),
	(
		&["python", "-m", "pytest", "--last-failed"],
		"",
		"",
		"--last-failed",
	),
	(&[".venv/bin/pytest", "--stepwise"], "", "", "--stepwise"),
	(&["bash", "-c", "cd a && pytest --lf"], "", "", "--lf"),
	(&["pytest"], "-q --lf", "", "--lf"),
	(&["pytest"], "", "[pytest]\naddopts = -q --lf\n", "--lf"),
	(
		&["pytest"],
		"",
		"[pytest]\naddopts =\n    -q\n    --sw\nx = 1\n",
		"--sw",
	),
	(
		&["pytest"],
		"",
		"[tool.pytest.ini_options]\naddopts = [\n\"-q\",\n\t\"--lf\",\n]\n",
		"--lf",
	),
	(
		&["pytest"],
		"",
		"[tool.pytest]\n  ini_options = { addopts = \"--lf\" }\n",
		"--lf",
	),
	(
		&["pytest"],
		"",
		"[tool.pytest.ini_options]\naddopts = \"\"\"\n-q\n--sw\n\"\"\"\n",
		"--sw",
	),
	(
		&["bats", "--filter-status", "failed", "a"],
		"",
		"",
		"--filter-status",
	),
	(
		&["bats", "--filter-status=failed", "a"],
		"",
		"",
		"--filter-status",
	),
];

fn choice(word_list: &[&str], added: &str, config: &str) -> Option<String> {
	let owned: Vec<String> = word_list.iter().map(|&word| word.to_owned()).collect();
	let variable_map = BTreeMap::from([("PYTEST_ADDOPTS".to_owned(), added.to_owned())]);
	remembered_choice(&owned, &variable_map, [config.to_owned()].into_iter())
}

#[test]
fn option_that_chooses_by_the_last_run_is_found_wherever_it_is_written() {
	for (word_list, added, config, wanted) in CHOICE_LIST {
		assert_eq!(
			choice(word_list, added, config).as_deref(),
			Some(wanted),
			"{word_list:?}"
		);
	}
}

#[test]
fn option_is_found_in_each_form_of_a_toml_setting() {
	for (config, wanted) in [
		(
			"[tool.pytest]\n  ini_options = { addopts = \"--lf\" }\n",
			"--lf",
		),
		(
			"[tool.pytest.ini_options]\naddopts = \"\"\"\n-q\n--sw\n\"\"\"\n",
			"--sw",
		),
	] {
		assert_eq!(
			choice(&["pytest"], "", config).as_deref(),
			Some(wanted),
			"{config}"
		);
	}
}

#[test]
fn other_words_are_no_remembered_choice() {
	for (word_list, config) in [
		(&["pytest", "--ff"][..], ""),
		(&["pytest", "--sw-reset"], ""),
		(&["pytest", "--last-failed-no-failures=all"], ""),
		(&["tool", "--lf"], ""),
		(&["bats", "--filter", "a"], ""),
		(
			&["pytest"],
			"[pytest]\naddopts = -q\nmarkers =\n    --lf: a mark\n",
		),
		(&["pytest"], "[pytest]\n# addopts = --lf\n"),
		(&["tool"], "[pytest]\naddopts = --lf\n"),
	] {
		assert_eq!(choice(word_list, "", config), None, "{word_list:?}");
	}
}
