use crate::Parser;
use crate::test_support::{parse_both, parse_stdout, view};

const HIDDEN: &str = "report not readable, hidden because it may hold secrets";
const SECRET: &str = "sample-value-1234";

fn report(secret: &str) -> String {
	format!(
		r#"[
 {{
  "RuleID": "generic-api-key",
  "Description": "Detected a Generic API Key.",
  "StartLine": 2,
  "EndLine": 2,
  "StartColumn": 10,
  "EndColumn": 49,
  "Match": "key = {secret}",
  "Secret": "{secret}",
  "File": "leak/bad.txt",
  "Commit": "20d89cd9",
  "Message": "one",
  "Fingerprint": "leak/bad.txt:generic-api-key:2"
 }}
]"#
	)
}

#[test]
fn leak_is_found_without_its_secret() {
	let stderr = format!("8:42PM TRC looking at {SECRET}\n8:42PM WRN leaks found: 1\n");
	let parsed = parse_both(
		&Parser::Gitleaks,
		report(SECRET).as_bytes(),
		stderr.as_bytes(),
	);
	assert_eq!(
		view(&parsed),
		["error leak/bad.txt:2:10 Detected a Generic API Key [generic-api-key]\ncommit 20d89cd9"]
	);
	assert!(!format!("{parsed:?}").contains(SECRET));
	assert!(parsed.text.contains("looking at REDACTED"));
	assert!(parsed.text.ends_with("leaks found: 1"));
}

#[test]
fn verbose_and_multiline_secret_is_redacted() {
	let stdout = format!(
		"Finding:     -----BEGIN KEY-----\n{SECRET}\n-----END KEY-----\nSecret:      -----BEGIN KEY-----\n{SECRET}\n-----END KEY-----\nRuleID:      private-key\nFile:        a.txt\n\n{json}",
		json = report("-----BEGIN KEY-----\\nsample-value-1234\\n-----END KEY-----")
	);
	let stderr = format!("read {SECRET}\n");
	let parsed = parse_both(&Parser::Gitleaks, stdout.as_bytes(), stderr.as_bytes());
	assert_eq!(parsed.finding_list.len(), 1);
	assert!(!format!("{parsed:?}").contains(SECRET), "{parsed:?}");
	assert!(parsed.text.starts_with(
		"Finding: REDACTED\nSecret: REDACTED\nRuleID:      private-key\nFile:        a.txt"
	));
}

#[test]
fn truncated_report_is_redacted_too() {
	let whole = report(SECRET);
	for end in 0..whole.len() {
		let parsed = parse_stdout(&Parser::Gitleaks, &whole.as_bytes()[..end]);
		assert!(!format!("{parsed:?}").contains("sample-v"), "{end}");
	}
	let compact = whole.replace(['\n', ' '], "");
	let cut = compact.trim_end_matches("}]");
	let parsed = parse_stdout(&Parser::Gitleaks, cut.as_bytes());
	assert_eq!(view(&parsed), [""; 0]);
	assert_eq!(parsed.text, HIDDEN);
}

#[test]
fn clean_run_and_broken_configuration() {
	let parsed = parse_both(
		&Parser::Gitleaks,
		b"[]\n",
		b"\x1b[90m8:42PM\x1b[0m \x1b[31mFTL\x1b[0m unable to load gitleaks config\n",
	);
	assert_eq!(view(&parsed), [""; 0]);
	assert_eq!(parsed.text, "8:42PM FTL unable to load gitleaks config");
	assert_eq!(
		parsed.refusal.as_deref(),
		Some("unable to load gitleaks config")
	);
}

#[test]
fn scan_that_missed_something_is_a_refusal_though_no_leak_was_found() {
	for (stderr, refusal) in [
		(
			"3:44PM ERR [git] fatal: not a git repository\n3:44PM ERR error=\"stderr is not empty\"\n3:44PM INF no leaks found\n",
			Some("[git] fatal: not a git repository"),
		),
		(
			"3:44PM WRN skipping file: permission denied path=a.txt\n",
			Some("skipping file: permission denied path=a.txt"),
		),
		(
			"3:44PM WRN Invalid .gitleaksignore entry\n3:44PM INF no leaks found\n",
			None,
		),
	] {
		let parsed = parse_both(&Parser::Gitleaks, b"[]\n", stderr.as_bytes());
		assert_eq!(parsed.refusal.as_deref(), refusal);
	}
	let stderr = format!("3:44PM ERR cannot read {SECRET}\n");
	let parsed = parse_both(
		&Parser::Gitleaks,
		report(SECRET).as_bytes(),
		stderr.as_bytes(),
	);
	assert_eq!(parsed.refusal.as_deref(), Some("cannot read REDACTED"));
}

fn leak(description: &str, secret: &str) -> String {
	format!(
		r#"{{"RuleID":"pw","Description":"{description}","StartLine":1,"Match":"{secret}","Secret":"{secret}","File":"a"}}"#
	)
}

#[test]
fn report_in_another_format_is_hidden() {
	for stdout in [
		format!("RuleID,File,Secret\npw,a.txt,{SECRET}\n"),
		format!("{{\n \"runs\": [{{\"snippet\": {{\"text\": \"{SECRET}\"}}}}]\n}}\n"),
		format!("<failure>&#34;Secret&#34;: &#34;{SECRET}&#34;</failure>\n"),
		format!("RuleID:      pw\nFile:        a.txt\n\npw,{SECRET}\n"),
	] {
		let parsed = parse_both(
			&Parser::Gitleaks,
			stdout.as_bytes(),
			b"8:42PM WRN leaks found: 1\n",
		);
		assert_eq!(view(&parsed), [""; 0]);
		assert_eq!(parsed.text, format!("{HIDDEN}\n8:42PM WRN leaks found: 1"));
		assert_eq!(parsed.refusal.as_deref(), Some(HIDDEN));
	}
}

#[test]
fn log_line_on_stdout_is_kept() {
	let parsed = parse_stdout(&Parser::Gitleaks, b"8:42PM INF scanned\n[]\n");
	assert_eq!(parsed.text, "8:42PM INF scanned");
}

#[test]
fn secret_that_starts_with_another_secret_is_hidden_whole() {
	let stdout = format!(
		"[{short},{long}]",
		short = leak("d", "hunter2"),
		long = leak("d", "hunter2-prod-key")
	);
	let parsed = parse_both(
		&Parser::Gitleaks,
		stdout.as_bytes(),
		b"TRC skipping hunter2-prod-key and hunter2-x\n",
	);
	assert!(
		parsed
			.text
			.ends_with("TRC skipping REDACTED and REDACTED-x")
	);
}

#[test]
fn secret_in_a_description_is_hidden() {
	let stdout = format!("[{leak}]", leak = leak("found hunter2 here", "hunter2"));
	assert_eq!(
		view(&parse_stdout(&Parser::Gitleaks, stdout.as_bytes())),
		["error a:1 found REDACTED here [pw]"]
	);
}

#[test]
fn many_distinct_secrets_are_hidden_in_time() {
	let description = "Detected a Generic API Key.";
	let leak_list: Vec<_> = (0..5000_u32)
		.map(|index| leak(description, &format!("sample-value-{index}")))
		.collect();
	let stdout = format!("[{list}]", list = leak_list.join(","));
	let parsed = parse_both(
		&Parser::Gitleaks,
		stdout.as_bytes(),
		b"read sample-value-4999\n",
	);
	assert_eq!(parsed.finding_list.len(), 1);
	assert!(parsed.text.ends_with("read REDACTED"));
}
