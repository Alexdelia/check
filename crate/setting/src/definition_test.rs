use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use finding::Parser;

use crate::test_support::sample_load::{command_of, only_check, project};
use crate::{
	CacheRule, Check, FileArgument, FileRule, Kind, PartialExclude, Stage, ToolCommand, UnitRule,
};

const CHECK_CHANGE_LIST: [fn(&mut Check); 16] = [
	|check| check.cache = CacheRule::Never,
	|check| check.cache = CacheRule::For(Duration::from_secs(1)),
	|check| check.directory = PathBuf::from("a"),
	|check| drop(check.env_map.insert("A".to_owned(), "1".to_owned())),
	|check| check.file = rule("a"),
	|check| check.file.addition = Some(Box::new(rule("a"))),
	|check| {
		check.file.global_exclude = Arc::new(PartialExclude {
			pattern_list: vec!["b".to_owned(), "!a".to_owned()],
			..PartialExclude::default()
		});
	},
	|check| {
		check
			.file
			.partial_exclude_list
			.push(PartialExclude::default());
	},
	|check| check.file.shebang_list.push("sh".to_owned()),
	|check| check.file.text = true,
	|check| check.input = None,
	|check| check.input = Some(rule("a")),
	|check| check.network = true,
	|check| check.pass_env_list.push("A".to_owned()),
	|check| check.unit = UnitRule::Project,
	|check| {
		check.unit = UnitRule::Directory {
			marker: "a".to_owned(),
		};
	},
];

const COMMAND_CHANGE_LIST: [fn(&mut ToolCommand); 13] = [
	|command| command.argv.push("a".to_owned()),
	|command| command.config_name_list.push("a".to_owned()),
	|command| command.config_path_list.push(PathBuf::from("a")),
	|command| command.file_argument = FileArgument::Unused,
	|command| command.file_limit = Some(1),
	|command| command.finding_exit_list.push(1_i32),
	|command| command.fix = Some(vec!["a".to_owned()]),
	|command| command.home_config_list.push("a".to_owned()),
	|command| command.parser = Parser::Gcc,
	|command| command.pass_exit_list.push(1_i32),
	|command| command.program_list.push("a".to_owned()),
	|command| command.variant_list.push(Vec::new()),
	|command| command.warning_fails = true,
];

const SAMPLE: &str = "[check.x]\ncommand = [\"x\"]\nfile = [\"*\"]\ninput = [\"lib\"]\n";

fn changed_by_check(change: fn(&mut Check)) -> String {
	let mut check = only_check(SAMPLE);
	change(&mut check);
	check.definition()
}

fn changed_by_command(change: fn(&mut ToolCommand)) -> String {
	let mut check = only_check(SAMPLE);
	let mut command = command_of(check.clone());
	change(&mut command);
	check.kind = Kind::Command(command);
	check.definition()
}

fn rule(include: &str) -> FileRule {
	FileRule::new(&[include.to_owned()], &[]).unwrap()
}

#[test]
fn every_other_field_changes_it() {
	let mut definition_list: Vec<String> = CHECK_CHANGE_LIST
		.into_iter()
		.map(changed_by_check)
		.chain(COMMAND_CHANGE_LIST.into_iter().map(changed_by_command))
		.chain([only_check(SAMPLE).definition()])
		.collect();
	let count = definition_list.len();
	definition_list.sort();
	definition_list.dedup();
	assert_eq!(definition_list.len(), count);
}

#[test]
fn key_order_does_not_matter() {
	let one = only_check(
		"[check.x]\ncommand = [\"x\"]\nenv = { A = \"1\", B = \"2\" }\npass_env = [\"C\", \"D\"]\nnetwork = true\n",
	);
	let other = only_check(
		"[check.y]\nnetwork = true\npass_env = [\"D\", \"C\", \"D\"]\nenv = { B = \"2\", A = \"1\" }\ncommand = [\"x\"]\n",
	);
	assert_eq!(one.definition(), other.definition());
}

#[test]
fn field_that_changes_no_verdict_is_left_out() {
	let check = only_check(SAMPLE);
	let changed = Check {
		after_list: vec!["a".to_owned()],
		description: Some("a".to_owned()),
		hint: Some("a".to_owned()),
		lane: Some("a".to_owned()),
		name: "a".to_owned(),
		preset: Some("a".to_owned()),
		slot: Some(3),
		stage: Stage::Manual,
		timeout: None,
		..check.clone()
	};
	assert_eq!(check.definition(), changed.definition());
}

#[test]
fn list_a_negation_belongs_to_changes_it() {
	let own = "[check.x]\ncommand = [\"x\"]\n";
	let in_global = project(&format!(
		"exclude = [\"b\", \"!c\"]\n{own}exclude = [\"a\"]\n"
	));
	let in_own = project(&format!("{own}exclude = [\"a\", \"b\", \"!c\"]\n"));
	assert_ne!(
		in_global.check_list[0].definition(),
		in_own.check_list[0].definition()
	);
}

#[test]
fn global_and_own_exclude_that_do_the_same_are_equal() {
	let own = "[check.x]\ncommand = [\"x\"]\n";
	let global =
		|pattern: &str| only_check(&format!("exclude = [\"{pattern}\"]\n{own}")).definition();
	assert_eq!(
		global("a"),
		only_check(&format!("{own}exclude = [\"a\"]\n")).definition()
	);
	assert_ne!(global("a"), global("b"));
	assert_ne!(global("a"), only_check(own).definition());
}

#[test]
fn text() {
	insta::assert_snapshot!(only_check(SAMPLE).definition());
}

#[test]
fn definition_for_1_file_only_leaves_out_which_files_are_given() {
	let check = only_check(SAMPLE);
	let mut other = check.clone();
	other.file = rule("a");
	assert_eq!(check.file_definition(), other.file_definition());
	assert_ne!(check.file_definition(), check.definition());
	other.input = None;
	assert_ne!(check.file_definition(), other.file_definition());
}
