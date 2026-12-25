use std::path::PathBuf;

use crate::PresetReach;
use crate::preset::test_support::Request;

fn reads_every_file(name: &str, config: &str) -> bool {
	Request::default().file("biome.json", config).reach(name) == PresetReach::every_file()
}

#[test]
fn rule_that_reads_other_modules_makes_every_file_an_input() {
	for config in [
		r#"{ "linter": { "domains": { "project": "all" } } }"#,
		r#"{ "linter": { "domains": { "types": "recommended" } } }"#,
		r#"{ "linter": { "domains": { "later": "all" } } }"#,
		r#"{ "linter": { "rules": { "correctness": { "noUnresolvedImports": "error" } } } }"#,
		r#"{ "linter": { "rules": { "nursery": { "noImportCycles": { "level": "on" } } } } }"#,
		r#"{ "linter": { "rules": { "preset": "all" } } }"#,
		r#"{ "overrides": [{ "linter": { "domains": { "project": "all" } } }] }"#,
		r#"{ "extends": ["@shared/biome"] }"#,
		"{ broken",
	] {
		assert!(reads_every_file("biome", config), "{config}");
	}
}

#[test]
fn rule_that_reads_only_its_file_adds_no_input() {
	for config in [
		"",
		r#"{ "linter": { "rules": { "correctness": "error", "suspicious": { "noVar": "off" } } } }"#,
		r#"{ "linter": { "domains": { "project": "none", "react": "all" } } }"#,
		r#"{ "linter": { "rules": { "suspicious": { "noImportCycles": "off" } } } }"#,
		r#"{ "linter": { "rules": { "style": { "useImportExtensions": { "level": "off" } } } } }"#,
	] {
		assert!(!reads_every_file("biome", config), "{config}");
	}
	assert!(!reads_every_file(
		"biome-format",
		r#"{ "linter": { "domains": { "project": "all" } } }"#
	));
	assert!(reads_every_file("biome-format", "{ broken"));
}

#[test]
fn rule_turned_on_by_an_extended_configuration_or_an_argument_counts() {
	let extended = Request::default()
		.file("biome.json", r#"{ "extends": ["./dx/base.jsonc"] }"#)
		.file(
			"dx/base.jsonc",
			"{ \"linter\": { \"domains\": { \"project\": \"all\", } } } // on",
		)
		.reach("biome");
	assert_eq!(extended, PresetReach::every_file());
	let named = Request::default()
		.argument(&["--only=project"])
		.reach("biome");
	assert_eq!(named, PresetReach::every_file());
}

#[test]
fn plugin_is_an_input_of_the_lint() {
	let request = Request::default()
		.file(
			"biome.json",
			r#"{ "extends": ["./dx/base.json"], "plugins": ["./rule.grit"] }"#,
		)
		.file(
			"dx/base.json",
			r#"{ "overrides": [{ "plugins": [{ "path": "./dx/other.grit" }] }] }"#,
		)
		.file("dx/other.grit", "`{`")
		.file("rule.grit", "`foo($x)`");
	let mut found = request.command("biome").config_path_list;
	found.sort();
	assert_eq!(
		found,
		["dx/base.json", "dx/other.grit", "rule.grit"].map(PathBuf::from)
	);
	assert_eq!(request.reach("biome"), PresetReach::default());
}
