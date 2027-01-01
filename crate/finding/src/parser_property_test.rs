use proptest::collection::vec;
use proptest::prelude::{ProptestConfig, any, proptest};
use proptest::sample::{Index, select};

use crate::Parser;
use crate::test_support::{guess_bytes, parse_both, sample};

const SAMPLE_LIST: &[&[u8]] = &[
	sample::BIOME_JSON,
	sample::CARGO_DENY,
	sample::CARGO_OUTDATED,
	sample::HADOLINT_SARIF,
	sample::RUFF_JSON,
	sample::STATIX_JSON,
	b"src/a.rs:1:2: error: message [code]\n",
	b"Diff in /repo/a.rs:1:\n-a\n+b\n",
	b"error[E1]: message\n --> src/a.rs:1:2\n  |\n",
	b"a -- ./Cargo.toml:\n\tserde\nerror when handling a: b at line 1, column 2\n",
	b"Finding: x\nSecret: y\nRuleID: z\n",
	b"a.nix>1:2:W:3:[name] message\n",
];

const NOTIFICATION: &[u8] =
	br#"{"runs":[{"invocations":[{"toolExecutionNotifications":[{"message":{"text":"a"}}]}]}]}"#;

const JSON_LIST: &[(&Parser, &[u8])] = &[
	(&Parser::Biome, sample::BIOME_JSON),
	(&Parser::Cargo, sample::CARGO_LINT),
	(&Parser::CargoDeny, sample::CARGO_DENY),
	(&Parser::CargoDeny, sample::CARGO_DENY_CONFIG),
	(&Parser::CargoOutdated, sample::CARGO_OUTDATED),
	(&Parser::Ruff, sample::RUFF_JSON),
	(&Parser::Sarif, NOTIFICATION),
	(&Parser::Sarif, sample::HADOLINT_SARIF),
	(&Parser::Statix, sample::STATIX_JSON),
];

fn parser_list() -> Vec<Parser> {
	let pattern = r"^(?P<path>[^:]+):(?P<line>\d+):(?P<message>.*)$";
	Parser::name_list()
		.iter()
		.filter_map(|name| Parser::from_name(name))
		.chain([Parser::Pattern(pattern.to_owned())])
		.collect()
}

fn check_guess(output: &[u8]) {
	for finding in guess_bytes(&["src/a.rs", "a.nix", "a.sh"], output) {
		assert!(finding.is_guess);
		assert!(!finding.message.replace('\t', "").contains(char::is_control));
		assert!(finding.line != Some(0) && finding.column != Some(0));
	}
}

fn check(parser: &Parser, stdout: &[u8], stderr: &[u8]) {
	let parsed = parse_both(parser, stdout, stderr);
	assert!(!parsed.text.contains('\u{1b}'));
	for finding in &parsed.finding_list {
		assert_eq!(finding.message.lines().count(), 1);
		assert!(finding.line != Some(0) && finding.column != Some(0));
		assert!(
			finding
				.detail
				.iter()
				.all(|detail| detail.lines().count() <= 6)
		);
	}
}

fn value_start_list(sample: &str) -> Vec<usize> {
	sample
		.match_indices('"')
		.map(|(offset, _)| offset)
		.filter(|offset| sample.split_at(*offset).0.trim_end().ends_with(':'))
		.map(|offset| offset.saturating_add(1))
		.collect()
}

proptest! {
	#![proptest_config(ProptestConfig { cases: 64, failure_persistence: None, ..ProptestConfig::default() })]

	#[test]
	fn arbitrary_byte_never_panics(
		parser in select(parser_list()),
		stdout in vec(any::<u8>(), 0..200),
		stderr in vec(any::<u8>(), 0..200),
	) {
		check(&parser, &stdout, &stderr);
		check_guess(&stdout);
	}

	#[test]
	fn escape_written_in_json_never_reaches_the_text(
		(parser, sample) in select(JSON_LIST),
		index in any::<Index>(),
	) {
		let text = str::from_utf8(sample).unwrap();
		let start_list = value_start_list(text);
		let start = start_list[index.index(start_list.len())];
		let (before, after) = text.split_at(start);
		let escaped = format!(
			"{before}\\u001b[31mx\\u001b[0m{after}"
		);
		check(parser, escaped.as_bytes(), escaped.as_bytes());
	}

	#[test]
	fn damaged_sample_never_panics(
		parser in select(parser_list()),
		sample in select(SAMPLE_LIST),
		cut in any::<Index>(),
		noise in vec(any::<u8>(), 0..4),
	) {
		let at = cut.index(sample.len());
		let truncated = &sample[..at];
		let damaged = [truncated, &noise, &sample[at..]].concat();
		check(&parser, truncated, &damaged);
		check(&parser, &damaged, b"");
		check_guess(&damaged);
	}
}
