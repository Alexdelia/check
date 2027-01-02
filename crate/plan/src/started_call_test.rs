use std::ffi::OsString;

use crate::check_survey::CheckSurvey;
use crate::started_call::StartedCall;
use crate::survey::Survey;
use crate::test_support::bench::Bench;

const CHOOSING: &str = "[pytest]\naddopts = -q --lf\n";
const PLAIN: &str = "[pytest]\n";

const CONFIG_LIST: [(&str, &str); 16] = [
	("command = [\"pytest\"]\n", "pytest.ini"),
	(
		"command = [\"pytest\"]\ndirectory = \"one/deep\"\n",
		"one/tox.ini",
	),
	("command = [\"pytest\", \"one\"]\n", "one/pytest.ini"),
	(
		"command = [\"pytest\", \"./two/../one/deep\"]\n",
		"one/pytest.ini",
	),
	("command = [\"pytest\", \"{root}/one\"]\n", "one/pytest.ini"),
	(
		"command = [\"pytest\", \"one/test_a.py::test_a\"]\n",
		"one/pytest.ini",
	),
	(
		"command = [\"pytest\", \"with space\"]\n",
		"with space/pytest.ini",
	),
	(
		"command = [\"pytest\", \"deep\"]\ndirectory = \"one\"\n",
		"one/deep/pytest.ini",
	),
	(
		"command = [\"pytest\"]\nvariant = [[\"two\"], [\"one\"]]\n",
		"one/pytest.ini",
	),
	(
		"command = [\"bash\", \"-c\", \"cd one && pytest\"]\n",
		"one/pytest.ini",
	),
	(
		"command = [\"pytest\"]\nfile = [\"test_*.py\"]\ninput = []\n",
		"one/pytest.ini",
	),
	(
		"command = [\"pytest\", \"-c\", \"dx/p.ini\", \"one\"]\n",
		"dx/p.ini",
	),
	(
		"command = [\"pytest\", \"-qc\", \"dx/p.ini\"]\n",
		"dx/p.ini",
	),
	("command = [\"pytest\", \"-cdx/p.ini\"]\n", "dx/p.ini"),
	(
		"command = [\"pytest\", \"--config-file=dx/p.ini\"]\n",
		"dx/p.ini",
	),
	(
		"command = [\"pytest\", \"--config-file\", \"../dx/p.ini\"]\ndirectory = \"one\"\n",
		"dx/p.ini",
	),
];

fn choice(more: &str, file_list: &[(&str, &str)], added: &str) -> Option<String> {
	let bench = Bench::new(&format!("[check.t]\n{more}"), file_list);
	let workspace = bench.workspace();
	let survey = Survey::new(workspace.view(), &workspace.project.exclude);
	let check_survey = CheckSurvey::new(&workspace.project.check_list[0], &survey).unwrap();
	let variable_list: [(OsString, OsString); 1] = [("PYTEST_ADDOPTS".into(), added.into())];
	StartedCall::new(&check_survey, &variable_list).remembered_choice()
}

#[test]
fn option_in_a_variant_is_found() {
	for more in [
		"command = [\"pytest\", \"-q\"]\nvariant = [[\"-x\"], [\"--lf\"]]\n",
		"command = [\"pytest\", \"{variant}\", \"one\"]\nvariant = [[\"--lf\"]]\n",
		"command = [\"uv\", \"run\", \"{variant}\"]\nvariant = [[\"pytest\", \"--lf\"]]\n",
	] {
		assert_eq!(choice(more, &[], "").as_deref(), Some("--lf"), "{more}");
	}
}

#[test]
fn option_in_a_configuration_pytest_reads_is_found() {
	for (more, config) in CONFIG_LIST {
		let file_list = [
			("one/m.ini", ""),
			("one/test_a.py", ""),
			("one/deep/test_b.py", ""),
			(config, CHOOSING),
		];
		assert_eq!(
			choice(more, &file_list, "").as_deref(),
			Some("--lf"),
			"{more} {config}"
		);
	}
}

#[test]
fn place_named_by_the_variable_is_found() {
	let more = "command = [\"pytest\"]\n";
	let file_list = [("dx/p.ini", CHOOSING), ("one/pytest.ini", CHOOSING)];
	for added in ["--lf", "-c dx/p.ini", "one"] {
		assert_eq!(
			choice(more, &file_list, added).as_deref(),
			Some("--lf"),
			"{added}"
		);
	}
	assert_eq!(choice(more, &file_list, "-q"), None);
}

#[test]
fn option_in_a_file_of_arguments_is_found() {
	let file_list = [
		("dx/opt", "-q\n--lf\n"),
		("dx/one", "one\n"),
		("dx/outer", "@dx/opt\n"),
		("dx/added.toml", "[pytest]\naddopts = [\"@dx/opt\"]\n"),
		("one/pytest.ini", CHOOSING),
	];
	for word in ["@dx/opt", "@dx/one", "@dx/outer", "-cdx/added.toml"] {
		let more = format!("command = [\"pytest\", \"{word}\"]\n");
		assert_eq!(
			choice(&more, &file_list, "").as_deref(),
			Some("--lf"),
			"{word}"
		);
	}
	let more = "command = [\"pytest\"]\n";
	assert_eq!(choice(more, &file_list, "@dx/opt").as_deref(), Some("--lf"));
	assert_eq!(choice(more, &file_list, "@dx/gone"), None);
}

#[test]
fn configuration_pytest_does_not_read_is_no_choice() {
	let file_list = [
		("one/m.ini", ""),
		("one/pytest.ini", PLAIN),
		("one/test_a.py", ""),
		("two/pytest.ini", CHOOSING),
	];
	for more in [
		"command = [\"pytest\", \"one\"]\n",
		"command = [\"pytest\"]\nfile = [\"one/test_*.py\"]\ninput = []\n",
		"command = [\"tool\", \"two\"]\n",
	] {
		assert_eq!(choice(more, &file_list, ""), None, "{more}");
	}
}
