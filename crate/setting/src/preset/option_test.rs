use std::collections::BTreeSet;

use ::policy::{CommitMessage, Policy, ProhibitedPattern};
use toml::Value;

use crate::preset::test_support::{Request, found};
use crate::{CoverageRule, Kind, TestRule, preset_list};

fn date() -> Value {
	Value::Datetime("2026-12-23".parse().unwrap())
}

fn policy(request: &Request, name: &str) -> Policy {
	let Kind::Policy(policy) = request.build(name).unwrap() else {
		panic!("{name} is no policy");
	};
	policy
}

fn rule(request: &Request, name: &str) -> TestRule {
	let Kind::Test(rule) = request.build(name).unwrap() else {
		panic!("{name} is no test");
	};
	rule
}

fn refusal(name: &str, option: &str, value: impl Into<Value>) -> String {
	Request::default()
		.option(option, value)
		.with_required(found("ruff"))
		.build(name)
		.unwrap_err()
}

#[test]
fn every_listed_option_is_read() {
	for preset in preset_list() {
		for option in preset.option {
			let refused = Request::default()
				.with_required(preset)
				.option(option, date())
				.build(preset.name)
				.unwrap_err();

			assert!(
				refused.starts_with(&format!("key '{option}' must be ")),
				"{name}: {refused}",
				name = preset.name
			);
		}
	}
}

#[test]
fn option_that_is_read_is_listed() {
	let known: BTreeSet<&str> = preset_list()
		.iter()
		.flat_map(|preset| preset.option)
		.copied()
		.collect();
	for preset in preset_list() {
		for option in known.iter().filter(|name| !preset.option.contains(name)) {
			let built = Request::default()
				.with_required(preset)
				.option(option, date())
				.build(preset.name);

			assert!(built.is_ok(), "{name}: {built:?}", name = preset.name);
		}
	}
}

#[test]
fn wrong_value_names_the_option_and_what_it_takes() {
	insta::assert_snapshot!(
		[
			refusal("file-size", "limit", "300"),
			refusal("file-size", "limit", 0_i32),
			refusal("file-size", "limit", -1_i32),
			refusal("large-file", "limit", "1 potato"),
			refusal("large-file", "limit", 0_i32),
			refusal("commit-message", "body", "yes"),
			refusal("commit-message", "pattern", ""),
			refusal("coverage", "line", 101_i32),
			refusal("coverage", "line", f64::NAN),
			refusal("rustfmt", "edition", 2024_i32),
			refusal("rustfmt", "edition", "2020"),
			refusal("nix-build", "attribute", "default"),
			refusal("nix-build", "attribute", Value::Array(Vec::new())),
			refusal("clippy", "lint", vec![1_i32]),
			refusal("clippy", "lint", vec![""]),
		]
		.join("\n"),
		@r#"
	key 'limit' must be an integer over 0, not "300"
	key 'limit' must be an integer over 0, not 0
	key 'limit' must be an integer over 0, not -1
	key 'limit' must be a size such as 500000 or "1MB", not "1 potato"
	key 'limit' must be a size such as 500000 or "1MB", not 0
	key 'body' must be true or false, not "yes"
	key 'pattern' must be a string that is not empty, not ""
	key 'line' must be a number from 0 to 100, not 101
	key 'line' must be a number from 0 to 100, not nan
	key 'edition' must be one of "2015", "2018", "2021", "2024", not 2024
	key 'edition' must be one of "2015", "2018", "2021", "2024", not "2020"
	key 'attribute' must be a list of strings, not empty, not "default"
	key 'attribute' must be a list of strings, not empty, not []
	key 'lint' must be a list of strings, not empty, not [1]
	key 'lint' must be a list of strings, not empty, not [""]
	"#
	);
}

#[test]
fn pattern_that_does_not_compile_is_refused_at_load() {
	insta::assert_snapshot!(
		[
			refusal("pattern", "pattern", "("),
			refusal("commit-message", "pattern", "a{2,1}"),
		]
		.join("\n"),
		@"
	key 'pattern': invalid regex: unclosed group
	key 'pattern': invalid regex: invalid repetition count range, the start must be <= the end
	"
	);
}

#[test]
fn missing_option_says_how_to_write_it() {
	insta::assert_snapshot!(
		[
			Request::default().build("pattern").unwrap_err(),
			Request::default().build("nix-build").unwrap_err(),
		]
		.join("\n"),
		@r#"
	key 'pattern' is required: a regular expression in a string
	key 'attribute' is required: a list of flake outputs such as ["default"]
	"#
	);
}

#[test]
fn policy_defaults() {
	let request = Request::default();

	assert_eq!(
		policy(&request, "file-size"),
		Policy::FileSize { limit: 300 }
	);
	assert_eq!(
		policy(&request, "large-file"),
		Policy::LargeFile { limit: 1 << 20_u32 }
	);
	assert_eq!(
		policy(&request, "commit-message"),
		Policy::CommitMessage(CommitMessage {
			ascii: false,
			body: true,
			convention: None,
			limit: 100,
			pattern: None,
		})
	);
}

#[test]
fn policy_options_reach_the_policy() {
	assert_eq!(
		policy(&Request::default().option("limit", 500_i32), "file-size"),
		Policy::FileSize { limit: 500 }
	);
	assert_eq!(
		policy(
			&Request::default()
				.option("ascii", true)
				.option("body", false)
				.option("limit", 72_i32)
				.option("pattern", "^feat"),
			"commit-message"
		),
		Policy::CommitMessage(CommitMessage {
			ascii: true,
			body: false,
			convention: None,
			limit: 72,
			pattern: Some("^feat".to_owned()),
		})
	);
	assert_eq!(
		policy(
			&Request::default()
				.option("message", "use the logger")
				.option("pattern", "dbg!"),
			"pattern"
		),
		Policy::Pattern(ProhibitedPattern {
			message: Some("use the logger".to_owned()),
			pattern: "dbg!".to_owned(),
		})
	);
}

#[test]
fn byte_limit_takes_a_number_or_a_size() {
	for (value, limit) in [
		(Value::from(500_i32), 500),
		(Value::from("500"), 500),
		(Value::from("12B"), 12),
		(Value::from("1MB"), 1_000_000),
		(Value::from("2 KiB"), 2_048),
		(Value::from("3kb"), 3_000),
		(Value::from("1MiB"), 1 << 20_u32),
		(Value::from("1GB"), 1_000_000_000),
		(Value::from("1GiB"), 1 << 30_u32),
	] {
		assert_eq!(
			policy(&Request::default().option("limit", value), "large-file"),
			Policy::LargeFile { limit }
		);
	}
	for text in ["", "MB", "0MB", "-1MB", "1.5MB", "1TB", "99999999999GB"] {
		assert!(
			Request::default()
				.option("limit", text)
				.build("large-file")
				.is_err(),
			"{text}"
		);
	}
}

#[test]
fn coverage_threshold_is_full_unless_given() {
	let threshold = |request: &Request| rule(request, "coverage").coverage.unwrap();

	assert_eq!(
		threshold(&Request::default()),
		CoverageRule {
			function: 100.0,
			line: 100.0,
			region: 100.0,
		}
	);
	assert_eq!(
		threshold(
			&Request::default()
				.option("function", 0_i32)
				.option("line", 95.5_f64)
				.option("region", 90_i32)
		),
		CoverageRule {
			function: 0.0,
			line: 95.5,
			region: 90.0,
		}
	);
}

#[test]
fn selection_profile_and_configuration_reach_the_test() {
	let plain = rule(&Request::default(), "test");
	let tuned = rule(
		&Request::default()
			.argument(&["--workspace", "--all-features"])
			.config("dx/rust/nextest.toml")
			.option("profile", "coverage"),
		"test",
	);

	assert_eq!(plain.argument_list, ["--workspace"]);
	assert_eq!(
		(plain.config, plain.coverage, plain.profile),
		(None, None, None)
	);
	assert_eq!(tuned.argument_list, ["--workspace", "--all-features"]);
	assert_eq!(tuned.config, Some("dx/rust/nextest.toml".into()));
	assert_eq!(tuned.profile.as_deref(), Some("coverage"));
}
