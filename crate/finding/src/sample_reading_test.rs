use std::fmt::Write as _;

use crate::Parser;
use crate::test_support::{parse_stdout, sample, view};

const CARGO_LIST: &[(&str, &[u8])] = &[
	("biome", sample::BIOME_JSON),
	("biome", sample::BIOME_SARIF),
	("cargo", sample::CARGO_CONFIG_PATH),
	("cargo", sample::CARGO_LINK),
	("cargo", sample::CARGO_LINT),
	("cargo", sample::CARGO_MACRO),
	("cargo", sample::CARGO_MANIFEST_KEY),
	("cargo", sample::CARGO_TYPE),
	("cargo-deny", sample::CARGO_DENY),
	("cargo-deny", sample::CARGO_DENY_ADVISORY),
	("cargo-deny", sample::CARGO_DENY_CONFIG),
	("cargo-outdated", sample::CARGO_OUTDATED),
];

const LINTER_LIST: &[(&str, &[u8])] = &[
	("hadolint", sample::HADOLINT_SARIF),
	("ruff", sample::RUFF_JSON),
	("ruff", sample::RUFF_SARIF),
	("sarif", sample::BIOME_SARIF),
	("sarif", sample::HADOLINT_SARIF),
	("sarif", sample::RUFF_SARIF),
	("statix", sample::STATIX_JSON),
];

fn reading(sample_list: &[(&str, &[u8])]) -> String {
	let mut reading = String::new();
	for (name, sample) in sample_list {
		let parsed = parse_stdout(&Parser::from_name(name).unwrap(), sample);
		writeln!(
			reading,
			"== {name}\n{found}\nrefusal: {refusal}\n{text}",
			found = view(&parsed).join("\n"),
			refusal = parsed.refusal.as_deref().unwrap_or("none"),
			text = parsed.text,
		)
		.unwrap();
	}
	reading
}

#[test]
fn every_old_sample_reads_as_before() {
	assert_eq!(
		reading(CARGO_LIST),
		include_str!("test_support/sample/reading_cargo.txt")
	);
	assert_eq!(
		reading(LINTER_LIST),
		include_str!("test_support/sample/reading_linter.txt")
	);
}
