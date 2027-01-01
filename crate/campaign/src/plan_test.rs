use std::fs;
use std::path::Path;

use crate::hand_edit::hand_edit_list;
use crate::plan::{Plan, PlanFile};

fn refusal(text: &str) -> String {
	Plan::parsed(text, Path::new("plan.toml"))
		.expect_err("taken")
		.to_string()
}

#[test]
fn a_plan_that_can_judge_nothing_is_refused() {
	let head = "image = \"rust\"\nsource = [\"*\"]\n";
	let check = "[check.a]\ncommand = [\"true\"]\n";
	for (text, reason) in [
		(format!("{head}{check}"), "name 1 of `url` and `folder`"),
		(
			format!("url = \"u\"\n{head}{check}"),
			"`url` needs `commit`",
		),
		(
			format!("folder = \"f\"\n{head}[check]\n"),
			"`check` and `source` name nothing",
		),
		(
			format!("folder = \"f\"\n{head}[check.a]\ncommand = []\n"),
			"a command is empty",
		),
		(
			format!("folder = \"f\"\n{head}[check.a]\ncommand = [\"a\"]\nreader = \"odd\"\n"),
			"unknown variant",
		),
		(
			format!("folder = \"f\"\n{head}{check}on_push = true\n"),
			"unknown field `on_push`",
		),
		(
			format!("folder = \"f\"\nodd = 1\n{head}{check}"),
			"unknown field",
		),
	] {
		assert!(
			refusal(&text).contains(reason),
			"{text}: {told}",
			told = refusal(&text)
		);
	}
}

#[test]
fn a_variant_that_names_nothing_new_is_refused() {
	let head = "image = \"rust\"\nsource = [\"*\"]\n";
	let check = "[check.a]\ncommand = [\"true\"]\n";
	for (text, reason) in [
		(
			format!("folder = \"f\"\n{head}{check}[[variant]]\nsetting = \"a\"\ncommand = {{}}\n"),
			"`variant` needs `setting`",
		),
		(
			format!(
				"folder = \"f\"\nsetting = \"a\"\n{head}{check}[[variant]]\nsetting = \"b\"\ncommand = {{ b = [\"true\"] }}\n"
			),
			"names `b`, which is no check",
		),
		(
			format!(
				"folder = \"f\"\nsetting = \"a\"\n{head}{check}[[variant]]\nsetting = \"a\"\ncommand = {{}}\n"
			),
			"has the `setting` of the plan",
		),
	] {
		assert!(refusal(&text).contains(reason), "{text}");
	}
}

#[test]
fn every_plan_and_edit_of_the_crate_is_readable() {
	let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("plan");
	let mut count = 0_usize;
	for entry in fs::read_dir(folder).expect("no plan folder") {
		let path = entry.expect("no entry").path();
		let file = PlanFile::read(&path).unwrap_or_else(|trouble| panic!("{trouble}"));
		let edit_list =
			hand_edit_list(&file.edit_folder()).unwrap_or_else(|trouble| panic!("{trouble}"));
		assert!(!edit_list.is_empty(), "no edit by hand for {path:?}");
		count = count.saturating_add(1);
	}
	assert!(count > 0, "no plan");
}
