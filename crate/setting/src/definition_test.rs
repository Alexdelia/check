use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use finding::Parser;

use crate::folder_choice::marked_by;
use crate::test_support::folder_preset::folder_check;
use crate::test_support::sample_load::{command_of, only_check};
use crate::{
	ArgvGroup, CacheRule, Check, CommandGroup, DirectoryRule, FileArgument, FileRule, Kind,
	PartialExclude, Promise, Stage, ToolCommand, ToolFormat, UnitFolder, UnitRule,
};

const CHECK_CHANGE_LIST: [fn(&mut Check); 22] = [
	|check| check.cache = CacheRule::Never,
	|check| check.cache = CacheRule::For(Duration::from_secs(1)),
	|check| check.counted = Some(rule("a")),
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
	|check| check.promise = Promise::Given,
	|check| check.recorded = true,
	|check| check.start = DirectoryRule::Nearest,
	|check| check.start = DirectoryRule::Outermost,
	|check| {
		check.start = DirectoryRule::Nearest;
		check.folder_set = [PathBuf::from("a")].into();
	},
	|check| check.unit = UnitRule::Project,
	|check| {
		check.unit = UnitRule::Directory(UnitFolder {
			marker_list: marked_by("a"),
			rule: DirectoryRule::Nearest,
		});
	},
];

const COMMAND_CHANGE_LIST: [fn(&mut ToolCommand); 16] = [
	|command| command.argv.push("a".to_owned()),
	|command| command.argv_group_list.push(CommandGroup::default()),
	|command| command.config_name_list.push("a".to_owned()),
	|command| command.config_path_list.push(PathBuf::from("a")),
	|command| command.file_argument = FileArgument::Unused,
	|command| command.file_argument = FileArgument::Folder,
	|command| command.file_limit = Some(2),
	|command| command.finding_exit_list.push(1_i32),
	|command| command.fix = Some(vec!["a".to_owned()]),
	|command| command.home_config_list.push("a".to_owned()),
	|command| command.listing.push("a".to_owned()),
	|command| command.parser = Parser::Gcc,
	|command| command.pass_exit_list.push(1_i32),
	|command| command.program_list.push("a".to_owned()),
	|command| command.variant_list.push(Vec::new()),
	|command| command.warning_fails = true,
];

const FORMAT_CHANGE_LIST: [fn(&mut ToolFormat); 12] = [
	|format| format.argv.push("a".to_owned()),
	|format| format.argv_group_list.push(ArgvGroup::default()),
	|format| format.ask_argv = Some(vec!["a".to_owned()]),
	|format| format.beside = true,
	|format| format.config_name_list.push("a".to_owned()),
	|format| format.config_path_list.push(PathBuf::from("a")),
	|format| format.home_config_list.push("a".to_owned()),
	|format| format.list_argv = Some(vec!["a".to_owned()]),
	|format| format.listing.push("a".to_owned()),
	|format| format.program_list.push("a".to_owned()),
	|format| format.stdin = true,
	|format| format.argv.clear(),
];
const FORMAT_SAMPLE: &str = "[check.x]\nformat = [\"x\"]\ninput = []\n";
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

fn changed_by_format(change: fn(&mut ToolFormat)) -> String {
	let mut check = only_check(FORMAT_SAMPLE);
	let Kind::Format(format) = &mut check.kind else {
		panic!("sample is no format");
	};
	change(format);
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
fn every_field_of_a_format_changes_it() {
	let mut definition_list: Vec<String> = FORMAT_CHANGE_LIST
		.into_iter()
		.map(changed_by_format)
		.chain([only_check(FORMAT_SAMPLE).definition()])
		.collect();
	let count = definition_list.len();
	definition_list.sort();
	definition_list.dedup();
	assert_eq!(definition_list.len(), count);
}

#[test]
fn global_exclude_changes_only_which_files_are_given() {
	let excluding = |pattern: &str| only_check(&format!("exclude = [\"{pattern}\"]\n{SAMPLE}"));
	assert_ne!(excluding("a").definition(), excluding("b").definition());
	assert_eq!(
		excluding("a").file_definition(),
		only_check(SAMPLE).file_definition()
	);
	let whole = "[check.x]\ncommand = [\"x\"]\n";
	let project_wide = only_check(&format!("exclude = [\"a\"]\n{whole}"));
	assert_eq!(project_wide.definition(), only_check(whole).definition());
}

#[test]
fn list_a_negation_belongs_to_changes_it() {
	let in_global = only_check(&format!(
		"exclude = [\"b\", \"!c\"]\n{SAMPLE}exclude = [\"a\"]\n"
	));
	let in_own = only_check(&format!("{SAMPLE}exclude = [\"a\", \"b\", \"!c\"]\n"));
	assert_ne!(in_global.definition(), in_own.definition());
}

#[test]
fn exclude_by_folder_is_part_of_it() {
	let folder = "[check.x]\ncommand = [\"x\"]\nmarker = \"a\"\n";
	let line = "exclude = \"takes whole folders away\"\n";
	for (setting, expected) in [
		(format!("{folder}exclude = [\"b\"]\n"), true),
		(format!("{folder}exclude = [{{ regex = 'b' }}]\n"), true),
		(format!("exclude = [\"b\"]\n{folder}"), false),
		(format!("{SAMPLE}exclude = [\"b\"]\n"), false),
	] {
		let definition = only_check(&setting).definition();
		assert_eq!(definition.contains(line), expected, "{setting}");
	}
}

#[test]
fn verdict_of_a_folder_does_not_depend_on_exclude() {
	let folder = "[check.x]\ncommand = [\"x\"]\nmarker = \"a\"\n";
	let plain = only_check(folder);
	for setting in [
		format!("{folder}exclude = [\"b\"]\n"),
		format!("{folder}exclude = [\"b\", \"!b/c\", {{ regex = 'd' }}]\n"),
		format!("exclude = [\"b\", {{ regex = 'd' }}]\n{folder}"),
	] {
		let check = only_check(&setting);
		assert_eq!(
			check.judged_definition(),
			plain.judged_definition(),
			"{setting}"
		);
		assert_ne!(check.definition(), plain.definition(), "{setting}");
	}
	assert_ne!(plain.judged_definition(), plain.definition());
	let by_file = only_check(SAMPLE);
	assert_eq!(by_file.judged_definition(), by_file.definition());
	let given = |exclude: &str| {
		let setting = format!("[check.lock]\nexclude = [\"{exclude}\"]\n");
		folder_check(&setting, &[("one/lock.toml", "")]).unwrap()
	};
	assert_ne!(
		given("one/a").judged_definition(),
		given("one/b").judged_definition()
	);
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
