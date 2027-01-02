use crate::test_support::{parse_both, parse_stdout};
use crate::{Parser, ToolOutput};

const JSON_NAME_LIST: [&str; 11] = [
	"biome",
	"cargo-deny",
	"cargo-outdated",
	"deadnix",
	"gitleaks",
	"hadolint",
	"json",
	"ruff",
	"sarif",
	"shellcheck",
	"typos",
];

#[test]
fn every_name_gives_its_own_parser() {
	let mut seen_list = Vec::new();
	for name in Parser::name_list() {
		let parser = Parser::from_name(name).unwrap();
		assert!(!seen_list.contains(&parser), "{name}");
		seen_list.push(parser);
	}
	assert_eq!(seen_list.len(), 21);
	assert!(Parser::name_list().is_sorted());
}

#[test]
fn pattern_and_unknown_have_no_name() {
	assert_eq!(Parser::from_name("pattern"), None);
	assert_eq!(Parser::from_name("Cargo"), None);
}

#[test]
fn clean_run_gives_nothing() {
	for name in Parser::name_list() {
		if *name == "tap" {
			continue;
		}
		let parsed = parse_stdout(&Parser::from_name(name).unwrap(), b"");
		assert!(parsed.finding_list.is_empty(), "{name}");
		assert_eq!(parsed.text, "", "{name}");
		assert_eq!(parsed.refusal, None, "{name}");
	}
}

#[test]
fn unreadable_output_lands_in_text_and_an_unreadable_report_is_a_refusal() {
	let stdout = b"[{\"code\": \"F4\n{\"reason\":3}\nplain line";
	let stderr = b"{\"type\":\nTraceback";
	for name in Parser::name_list() {
		if *name == "path-list" {
			continue;
		}
		let parsed = Parser::from_name(name)
			.unwrap()
			.parse(ToolOutput { stderr, stdout });
		assert_eq!(
			parsed.finding_list.is_empty(),
			!matches!(*name, "statix" | "tap"),
			"{name}"
		);
		assert_eq!(
			parsed.refusal.is_some(),
			JSON_NAME_LIST.contains(name),
			"{name}"
		);
		let shown = if *name == "gitleaks" {
			"report not readable, hidden because it may hold secrets"
		} else {
			"[{\"code\": \"F4\n{\"reason\":3}\nplain line"
		};
		assert_eq!(
			parsed.text,
			format!("{shown}\n{{\"type\":\nTraceback"),
			"{name}"
		);
	}
}

#[test]
fn error_line_holds_no_private_character() {
	let stderr = b"note\nerror: bad \xff\xfe name\n";
	for parser in [Parser::Guess, Parser::Gcc, Parser::Sarif] {
		assert_eq!(
			parse_both(&parser, b"", stderr).error_line.as_deref(),
			Some("error: bad \u{FFFD}\u{FFFD} name"),
			"{parser:?}"
		);
	}
}
