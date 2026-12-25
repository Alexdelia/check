use crate::report::Report;
use crate::{Finding, Parsed};

fn reported(finding: Finding) -> Parsed {
	let mut report = Report::default();
	report.describe(finding);
	report.finish()
}

#[test]
fn message_is_1_line_without_period() {
	for (message, expected) in [
		("first\n   second  part.\n", "first second  part"),
		("wait...", "wait..."),
		("\u{1b}[1mbold\u{1b}[0m", "bold"),
		("", "reported"),
	] {
		let parsed = reported(Finding::error(message));
		assert_eq!(parsed.finding_list[0].message, expected);
	}
}

#[test]
fn text_line_holds_the_whole_finding() {
	let finding = Finding::warning("odd").at("a.rs").line(3).coded("x1");
	assert_eq!(
		reported(finding.detailed("do\n\nthat ")).text,
		"a.rs:3: warning: odd [x1]\n\tdo\n\tthat"
	);
	assert_eq!(reported(Finding::error("odd")).text, "odd");
}

#[test]
fn detail_is_bounded_and_text_is_not() {
	let detail = ["1", "2", "3", "4", "5", "6", "7"].join("\n");
	let parsed = reported(Finding::error("x").detailed(detail));
	assert_eq!(
		parsed.finding_list[0].detail.as_deref(),
		Some("1\n2\n3\n4\n5\n...")
	);
	assert!(parsed.text.ends_with("\t6\n\t7"));
	let fits = "1\n2\n3\n4\n5\n6";
	assert_eq!(
		reported(Finding::error("x").detailed(fits)).finding_list[0]
			.detail
			.as_deref(),
		Some(fits)
	);
}

#[test]
fn blank_code_and_detail_are_nothing() {
	let parsed = reported(Finding::error("x").coded(" ").detailed("\n \n"));
	assert_eq!(parsed.finding_list, [Finding::error("x")]);
}

#[test]
fn exact_duplicate_is_dropped() {
	let mut report = Report::default();
	report.describe(Finding::error("x.").at("a"));
	report.describe(Finding::error("x").at("a"));
	report.describe(Finding::error("x").at("b"));
	let parsed = report.finish();
	assert_eq!(parsed.finding_list.len(), 2);
	assert_eq!(parsed.text, "a: x\nb: x");
}

#[test]
fn line_without_a_file_is_named() {
	let finding = Finding::warning("odd").line(2);
	assert_eq!(reported(finding.clone()).text, "line 2: warning: odd");
	assert_eq!(reported(finding.column(6)).text, "line 2:6: warning: odd");
}

#[test]
fn control_character_never_reaches_the_text() {
	let mut report = Report::default();
	report.line("\u{1b}[31mone\u{1b}[0m  ");
	report.text("a\rtwo\u{7}");
	report.line("three  ");
	report.describe(Finding::error("x").at("\u{1b}[1ma"));
	assert_eq!(report.finish().text, "one\ntwo\nthree  \na: x");
}

#[test]
fn first_refusal_is_kept_as_1_line() {
	let mut report = Report::default();
	report.refuse("no\n  network.");
	report.refuse("other");
	assert_eq!(report.finish().refusal.as_deref(), Some("no network"));
}

#[test]
fn only_the_start_of_a_json_report_is_a_refusal() {
	for (line, is_refused) in [
		("{\"runs\": [", true),
		("[", true),
		("  [{\"file\": 1", true),
		("[err] odd", false),
		("[]", false),
		("plain", false),
	] {
		let mut report = Report::default();
		report.report_line(line);
		let parsed = report.finish();
		assert_eq!(parsed.refusal.is_some(), is_refused, "{line}");
		assert_eq!(parsed.text, line);
	}
}
