use crate::judged_script::JudgedScript;
use crate::survey::Survey;
use crate::test_support::bench::Bench;

#[test]
fn files_of_each_check_are_asked_for_once() {
	let bench = Bench::new(
		concat!(
			"[check.a]\npreset = \"shellcheck\"\nfile = [\"a/**\"]\n",
			"[check.b]\npreset = \"shellcheck\"\nfile = [\"b/**\"]\n",
			"[check.c]\npreset = \"ruff\"\n",
		),
		&[
			("a/tool", "#!/bin/sh\n"),
			("b/tool", "#!/bin/sh\n"),
			("c/tool", "#!/bin/sh\n"),
		],
	);
	let workspace = bench.workspace();
	let survey = Survey::new(workspace.view(), &workspace.project.exclude);
	let judged = JudgedScript::default();
	let position = |path: &str| survey.position(path.as_ref()).unwrap();
	let check_list = &workspace.project.check_list;

	assert!(judged.holds(&survey, check_list, "shellcheck", position("a/tool")));
	for (preset, path, is_judged) in [
		("shellcheck", "a/tool", true),
		("shellcheck", "b/tool", true),
		("shellcheck", "c/tool", false),
		("ruff", "a/tool", false),
		("typos", "a/tool", false),
	] {
		assert_eq!(
			judged.holds(&survey, &[], preset, position(path)),
			is_judged,
			"{preset} {path}"
		);
	}
}
