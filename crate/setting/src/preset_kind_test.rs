use std::path::Path;
use std::time::Duration;

use finding::Parser;

use crate::test_support::sample_load::{command_of, load_list, only_check};
use crate::{CacheRule, Check, FILE_NAME, Kind, Stage, TestRule};

fn argv(text: &str) -> Vec<String> {
	command_of(only_check(text)).argv
}

fn reads(check: &Check, path: &str) -> bool {
	check.input.as_ref().unwrap().selects(Path::new(path))
}

#[test]
fn preset_place_of_variant_disappears_without_variant() {
	assert_eq!(
		argv("preset = [\"suite\"]\n"),
		["cargo", "suite", "--workspace", "--", "--deny"]
	);
}

#[test]
fn preset_gives_its_defaults() {
	let check = only_check("preset = [\"shell-lint\"]\n");
	assert_eq!(check.preset.as_deref(), Some("shell-lint"));
	assert_eq!(
		check.description.as_deref(),
		Some("find mistakes in shell scripts")
	);
	assert_eq!(check.hint.as_deref(), Some("read the wiki"));
	assert_eq!(check.pass_env_list, ["LINT_OPTION"]);
	assert_eq!(check.input.as_ref().map(|input| input.text), None);
	assert!(check.file.selects(Path::new("a.sh")));
	assert!(!check.file.selects(Path::new("a.generated.sh")));
	assert!(check.file.needs_shebang(Path::new("a"), true));
	let command = command_of(check);
	assert_eq!(command.argv, ["shell-lint", "--json", "--strict", "--"]);
	assert_eq!(command.finding_exit_list, [1_i32, 2_i32]);
	assert_eq!(command.pass_exit_list, [0_i32]);
	let suite = only_check("preset = [\"suite\"]\n");
	assert_eq!(suite.lane.as_deref(), Some("cargo"));
	assert_eq!((suite.slot, suite.is_slot_fixed), (Some(4), false));
	assert_eq!(suite.stage, Stage::Push);
	assert!(reads(&suite, "a.rs"));
	assert!(!reads(&suite, "a.md"));
}

#[test]
fn check_keys_replace_what_the_preset_gives() {
	let check = only_check(
		"[check.own]\npreset = \"shell-lint\"\nargument = []\nconfig = \"dx/lint.toml\"\ndescription = \"d\"\n\
		directory = \"dx\"\nenv = { A = \"1\" }\nfile = [\"*.zsh\", \"*.sh\"]\nfinding_exit = [4, 3, 4]\n\
		fix = [\"repair\"]\nhint = \"h\"\nlane = \"l\"\nparser = \"gcc\"\npass_env = [\"OWN_*\", \"LINT_OPTION\"]\n\
		pass_exit = [0, 1]\nprogram = [\"sed\"]\nslot = 2\nstage = \"manual\"\ntimeout = \"9s\"\nwarning_fails = true\n",
	);
	assert_eq!(check.name, "own");
	assert_eq!(check.preset.as_deref(), Some("shell-lint"));
	assert_eq!(check.description.as_deref(), Some("d"));
	assert_eq!(check.directory, Path::new("dx"));
	assert_eq!(check.env_map["A"], "1");
	assert_eq!(check.hint.as_deref(), Some("h"));
	assert_eq!(check.lane.as_deref(), Some("l"));
	assert_eq!(check.pass_env_list, ["LINT_OPTION", "OWN_*"]);
	assert_eq!((check.slot, check.is_slot_fixed), (Some(2), true));
	assert_eq!(check.stage, Stage::Manual);
	assert_eq!(check.timeout, Some(Duration::from_secs(9)));
	assert!(check.file.selects(Path::new("a.zsh")));
	assert!(!check.file.selects(Path::new("a.bash")));
	assert!(!check.file.selects(Path::new("a.generated.sh")));
	assert!(!check.file.needs_shebang(Path::new("a"), true));
	let command = command_of(check);
	assert_eq!(
		command.argv,
		[
			"shell-lint",
			"--json",
			"--config",
			"{root}/dx/lint.toml",
			"--"
		]
	);
	assert_eq!(command.finding_exit_list, [3_i32, 4_i32]);
	assert_eq!(command.fix.unwrap(), ["repair"]);
	assert_eq!(command.parser, Parser::Gcc);
	assert_eq!(command.pass_exit_list, [0_i32, 1_i32]);
	assert_eq!(command.program_list, ["sed"]);
	assert!(command.warning_fails);
}

#[test]
fn warning_rule_of_a_preset_stays_until_it_is_given() {
	let fails = |text: &str| command_of(only_check(text)).warning_fails;
	assert!(fails("preset = [\"suite\"]\n"));
	assert!(fails("[check.suite]\nhint = \"a\"\n"));
	assert!(!fails("[check.suite]\nwarning_fails = false\n"));
	assert!(!fails(
		"[check.x]\ncommand = [\"x\"]\nwarning_fails = false\n"
	));
}

#[test]
fn passed_code_leaves_the_finding_codes_of_the_preset() {
	let command = command_of(only_check("[check.shell-lint]\npass_exit = [0, 1]\n"));
	assert_eq!(command.finding_exit_list, [2_i32]);
	assert_eq!(command.pass_exit_list, [0_i32, 1_i32]);
}

#[test]
fn cache_rule() {
	let day = CacheRule::For(Duration::from_hours(24));
	let cache = |text: &str| only_check(text).cache;
	let own = "[check.x]\ncommand = [\"x\"]\n";
	assert_eq!(cache(&format!("{own}cache = false\n")), CacheRule::Never);
	assert_eq!(cache(&format!("{own}cache = true\n")), CacheRule::Content);
	assert_eq!(
		cache(&format!("{own}cache = \"7d\"\n")),
		CacheRule::For(Duration::from_hours(168))
	);
	assert_eq!(cache(&format!("{own}network = true\n")), day);
	assert_eq!(
		cache(&format!("{own}network = true\ncache = true\n")),
		CacheRule::Content
	);
	assert_eq!(cache("preset = [\"web\"]\n"), day);
	assert_eq!(
		cache("preset = [\"web-short\"]\n"),
		CacheRule::For(Duration::from_mins(5))
	);
	assert_eq!(
		cache("[check.web-short]\ncache = false\n"),
		CacheRule::Never
	);
	assert!(only_check("preset = [\"web\"]\n").network);
	assert!(!only_check("[check.web]\nnetwork = false\n").network);
}

#[test]
fn option_reaches_the_preset() {
	let check = only_check("[check.limit]\nlimit = 0x10\n");
	assert_eq!(
		check.kind,
		Kind::Policy(policy::Policy::FileSize { limit: 16 })
	);
}

#[test]
fn command_named_like_a_preset_is_its_own_check() {
	let check = only_check("[check.newline]\ncommand = [\"x\"]\n");
	assert_eq!(check.preset, None);
	assert_eq!(command_of(check).argv, ["x"]);
}

#[test]
fn argument_reaches_a_test_preset() {
	let check = only_check("[check.unit-test]\nargument = [\"--package\", \"a\"]\n");
	assert_eq!(
		check.kind,
		Kind::Test(TestRule {
			argument_list: vec!["--package".to_owned(), "a".to_owned()],
			..TestRule::default()
		})
	);
}

#[test]
fn message_preset_keeps_its_stage() {
	assert_eq!(
		only_check("[check.message]\nstage = \"message\"\n").stage,
		Stage::Message
	);
}

#[test]
fn config_may_live_outside_of_the_repo() {
	let project = load_list(&[
		(
			FILE_NAME,
			"[check.shell-lint]\nconfig = \"/store/lint.toml\"\n",
		),
		("/store/lint.toml", ""),
	])
	.unwrap();
	assert_eq!(project.check_list.len(), 1);
}

#[test]
fn config_that_is_not_text_is_accepted() {
	let check = only_check("[check.shell-lint]\nconfig = \"binary.conf\"\n");
	assert_eq!(
		command_of(check).config_path_list,
		[Path::new("binary.conf")]
	);
}
