use crate::Parser;
use crate::test_support::{parse_stdout, sample, view};

fn result(result: &str, run: &str) -> Vec<String> {
	let text = format!(r#"{{"version":"2.1.0","runs":[{{"results":[{result}]{run}}}]}}"#);
	view(&parse_stdout(&Parser::Sarif, text.as_bytes()))
}

fn located(uri: &str, run: &str) -> Vec<String> {
	result(
		&format!(
			r#"{{"level":"error","message":{{"text":"x"}},"locations":[{{"physicalLocation":{{"artifactLocation":{{"uri":"{uri}","uriBaseId":"SRC"}}}}}}]}}"#
		),
		run,
	)
}

#[test]
fn real_report_is_read() {
	assert_eq!(
		view(&parse_stdout(&Parser::Sarif, sample::HADOLINT_SARIF)),
		[
			"warning Dockerfile:1:1 Always tag the version of an image explicitly [DL3006]",
			"warning Dockerfile:2:1 Use WORKDIR to switch to a directory [DL3003]",
			"warning Dockerfile:2:1 Use 'cd ... || exit' or 'cd ... || return' in case cd fails [SC2164]",
		]
	);
	assert_eq!(
		view(&parse_stdout(&Parser::Sarif, sample::RUFF_SARIF))[2],
		"error /repo/bad.py:5:9 Comparison to `None` should be `cond is None` [E711]\nReplace with `cond is None`: replace 5:4-5:13 with `x is None`"
	);
}

#[test]
fn uri_becomes_a_path() {
	assert_eq!(located("src/a%20b.py", ""), ["error src/a b.py x [-]"]);
	assert_eq!(
		located("file:///repo/a%25.py", ""),
		["error /repo/a%.py x [-]"]
	);
	assert_eq!(
		located(
			"a.py",
			r#","originalUriBaseIds":{"SRC":{"uri":"file:///repo/sub/"}}"#
		),
		["error /repo/sub/a.py x [-]"]
	);
}

#[test]
fn rule_completes_the_result() {
	let run = r#","tool":{"driver":{"rules":[{"id":"r0"},{"id":"r1","defaultConfiguration":{"level":"note"},"messageStrings":{"m":{"text":"no {0} in {1}"}},"shortDescription":{"text":"short"}}]}}"#;
	assert_eq!(
		result(
			r#"{"ruleIndex":1,"message":{"id":"m","arguments":["a","b"]}}"#,
			run
		),
		["info  no a in b [r1]"]
	);
	assert_eq!(result(r#"{"ruleId":"r1"}"#, run), ["info  short [r1]"]);
	assert_eq!(
		result(
			r#"{"ruleId":"r9","ruleIndex":-1,"message":{"text":"x"}}"#,
			run
		),
		["warning  x [r9]"]
	);
}

#[test]
fn passed_and_suppressed_results_are_not_findings() {
	assert_eq!(
		result(r#"{"kind":"pass","message":{"text":"x"}}"#, ""),
		[""; 0]
	);
	assert_eq!(
		result(
			r#"{"suppressions":[{"kind":"inSource"}],"message":{"text":"x"}}"#,
			""
		),
		[""; 0]
	);
	assert_eq!(
		result(
			r#"{"kind":"fail","suppressions":[{"kind":"external","status":"rejected"}],"message":{"text":"x"}}"#,
			""
		),
		["warning  x [-]"]
	);
}

#[test]
fn failure_of_the_tool_is_a_refusal_and_text() {
	let stdout = br#"{"runs":[{"results":null,"invocations":[{"executionSuccessful":false,"toolExecutionNotifications":[{"level":"error","message":{"text":"cannot read a.py"}}]}]}]}"#;
	let parsed = parse_stdout(&Parser::Sarif, stdout);
	assert_eq!(view(&parsed), [""; 0]);
	assert_eq!(parsed.text, "cannot read a.py");
	assert_eq!(parsed.refusal.as_deref(), Some("cannot read a.py"));
	for (run, refusal) in [
		(
			r#"{"invocations":[{"executionSuccessful":false}]}"#,
			Some("the tool says that it did not complete"),
		),
		(
			r#"{"invocations":[{"executionSuccessful":false}],"results":[{"message":{"text":"x"}}]}"#,
			None,
		),
		(
			r#"{"invocations":[{"executionSuccessful":true,"toolConfigurationNotifications":[{"level":"warning","message":{"text":"old rule"}}]}]}"#,
			None,
		),
	] {
		let text = format!(r#"{{"runs":[{run}]}}"#);
		let found = parse_stdout(&Parser::Sarif, text.as_bytes());
		assert_eq!(found.refusal.as_deref(), refusal, "{run}");
	}
}

#[test]
fn inactive_result_is_text() {
	let stdout = br#"{"runs":[{"results":[{"ruleId":"a","kind":"review","level":"note","message":{"text":"please review"}},{"ruleId":"s","suppressions":[{"kind":"inSource"}],"message":{"text":"known"},"locations":[{"physicalLocation":{"artifactLocation":{"uri":"a.c"},"region":{"startLine":3}}}]}]}]}"#;
	let parsed = parse_stdout(&Parser::Sarif, stdout);
	assert_eq!(view(&parsed), [""; 0]);
	assert_eq!(
		parsed.text,
		"review: info: please review [a]\nsuppressed: a.c:3: warning: known [s]"
	);
}

#[test]
fn markdown_is_read_when_text_is_missing() {
	assert_eq!(
		result(
			r#"{"message":{"markdown":"`teh` should be `the`"},"fixes":[{"description":{"markdown":"fix it"},"artifactChanges":[{"replacements":[{"deletedRegion":{"startLine":1,"startColumn":1,"endColumn":4},"insertedContent":{"text":"the"}}]}]}]}"#,
			""
		),
		["warning  `teh` should be `the` [-]\nfix it: replace 1:1-1:4 with `the`"]
	);
	let run = r#","tool":{"driver":{"rules":[{"id":"r1","messageStrings":{"m":{"markdown":"no {0}"}},"shortDescription":{"markdown":"short"}}]}}"#;
	assert_eq!(
		result(
			r#"{"ruleId":"r1","message":{"id":"m","arguments":["a"]}},{"ruleId":"r1"}"#,
			run
		),
		["warning  no a [r1]", "warning  short [r1]"]
	);
	assert_eq!(
		result(r#"{"message":{"text":"plain","markdown":"rich"}}"#, ""),
		["warning  plain [-]"]
	);
	let stdout = br#"{"runs":[{"invocations":[{"toolExecutionNotifications":[{"message":{"markdown":"crashed"}}]}]}]}"#;
	assert_eq!(parse_stdout(&Parser::Sarif, stdout).text, "crashed");
}
