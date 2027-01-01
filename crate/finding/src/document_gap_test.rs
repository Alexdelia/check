use crate::{Parser, ToolText, leftover};

const CANNOT_READ: &str = "cannot read src/b.py";
const INCOMPLETE: &str = "the tool says that it did not complete";
const JSON: &str = r#"{"path":"gen/a.py","line":1,"message":"bad"}"#;
const LOG: &str = r#"{"level":"error","msg":"cannot read src/b.py"}"#;
const RUFF: &str =
	r#"[{"code":"F401","filename":"gen/a.py","location":{"column":1,"row":1},"message":"unused"}]"#;
const TYPO: &str = r#"{"type":"typo","path":"gen/a.py","line_num":1,"byte_offset":0,"typo":"teh","corrections":["the"]}"#;

fn first_leftover(parser: &Parser, stdout: &str, stderr: &str) -> Option<String> {
	leftover(parser, &ToolText::new(stdout.into(), stderr.into()))
}

fn sarif(more: &str) -> String {
	format!(
		r#"{{"version":"2.1.0","runs":[{{"tool":{{"driver":{{"name":"x"}}}},"results":[{{"ruleId":"a","level":"error","message":{{"text":"bad"}},"locations":[{{"physicalLocation":{{"artifactLocation":{{"uri":"gen/a.py"}},"region":{{"startLine":1}}}}}}]}}]{more}}}]}}"#
	)
}

fn typed_sample_list() -> [(Parser, String); 7] {
	[
		(
			Parser::Biome,
			r#"{"diagnostics":[{"category":"lint","location":{"path":"gen/a.js","start":{"column":1,"line":1}},"message":"bad","severity":"error"}]}"#.to_owned(),
		),
		(
			Parser::Deadnix,
			r#"{"file":"gen/a.nix","results":[{"column":1,"line":1,"message":"bad"}]}"#.to_owned(),
		),
		(Parser::Hadolint, sarif("")),
		(Parser::Ruff, RUFF.to_owned()),
		(Parser::Sarif, sarif("")),
		(
			Parser::Shellcheck,
			r#"{"comments":[{"code":1,"file":"gen/a.sh","level":"error","line":1,"message":"bad"}]}"#.to_owned(),
		),
		(Parser::Typos, TYPO.to_owned()),
	]
}

#[test]
fn foreign_document_beside_a_typed_report_is_left_over() {
	for (parser, report) in typed_sample_list() {
		assert_eq!(first_leftover(&parser, &report, ""), None, "{parser:?}");
		for document in [LOG, r#"{"error":"cannot read src/b.py"}"#] {
			let after = format!("{report}\n{document}\n");
			for (stdout, stderr) in [(report.as_str(), document), (after.as_str(), "")] {
				assert_eq!(
					first_leftover(&parser, stdout, stderr).as_deref(),
					Some(document),
					"{parser:?} {stdout} {stderr}"
				);
			}
		}
	}
	let compiled = r#"{"reason":"compiler-artifact"}"#;
	assert_eq!(first_leftover(&Parser::Cargo, compiled, ""), None);
	assert_eq!(
		first_leftover(&Parser::Cargo, LOG, "").as_deref(),
		Some(LOG)
	);
}

#[test]
fn report_on_the_error_stream_counts_only_where_the_parser_reads_it() {
	assert_eq!(first_leftover(&Parser::Ruff, "", RUFF), None);
	assert_eq!(first_leftover(&Parser::Sarif, "", &sarif("")), None);
	assert!(first_leftover(&Parser::Hadolint, "", &sarif("")).is_some());
}

#[test]
fn sarif_that_says_it_is_incomplete_is_left_over() {
	let notified = |key: &str, level: &str| {
		format!(
			r#","invocations":[{{"executionSuccessful":true,"{key}":[{{{level}"message":{{"text":"{CANNOT_READ}"}}}}]}}]"#
		)
	};
	for (more, expected) in [
		(String::new(), None),
		(
			r#","invocations":[{"executionSuccessful":true}]"#.to_owned(),
			None,
		),
		(
			r#","invocations":[{"executionSuccessful":false}]"#.to_owned(),
			Some(INCOMPLETE),
		),
		(
			r#"},{"invocations":[{"executionSuccessful":true}]"#.to_owned(),
			Some(INCOMPLETE),
		),
		(
			notified("toolExecutionNotifications", r#""level":"warning","#),
			Some(CANNOT_READ),
		),
		(
			notified("toolExecutionNotifications", ""),
			Some(CANNOT_READ),
		),
		(
			notified("toolConfigurationNotifications", r#""level":"warning","#),
			Some(CANNOT_READ),
		),
		(
			notified("toolExecutionNotifications", r#""level":"note","#),
			None,
		),
	] {
		for parser in [Parser::Biome, Parser::Hadolint, Parser::Sarif] {
			assert_eq!(
				first_leftover(&parser, &sarif(&more), "").as_deref(),
				expected,
				"{parser:?} {more}"
			);
		}
	}
}

#[test]
fn json_document_without_a_finding_is_left_over() {
	for document in [
		r#"{"fatal":"cannot read src/b.py"}"#,
		r#"{"type":"crash","reason":"out of memory"}"#,
		r#"{"status":"incomplete"}"#,
		r#"{"complete":false}"#,
		r#"{"failed":["src/b.py"]}"#,
	] {
		let after = format!("{JSON}\n{document}\n");
		let before = format!("{document}\n{JSON}\n");
		let listed = format!("[{JSON},{document}]");
		for (stdout, stderr) in [
			(after.as_str(), ""),
			(&before, ""),
			(JSON, document),
			(&listed, ""),
		] {
			let found = first_leftover(&Parser::Json, stdout, stderr);
			assert_eq!(found.as_deref(), Some(document), "{stdout} {stderr}");
		}
	}
}

#[test]
fn clean_file_of_a_json_list_that_says_more_is_left_over() {
	for more in [
		r#""status":"crashed""#,
		r#""status":"skipped""#,
		r#""state":"not read""#,
		r#""note":"cannot parse""#,
		r#""timedOut":true"#,
		r#""skipped":true"#,
		r#""hasParseErrors":true"#,
		r#""complete":false"#,
		r#""is_parsed":false"#,
		r#""fatalErrorCount":1"#,
		r#""exit_code":2"#,
		r#""detail":{"cause":"out of memory"}"#,
		r#""detail":{"aborted":true}"#,
		r#""ignored":["src/c.py"]"#,
		r#""log":[{"text":"cannot read"}]"#,
	] {
		let item = format!(r#"{{"file":"src/b.py","messages":[],{more}}}"#);
		for listed in [format!("[{JSON},{item}]"), format!("[{item},{JSON}]")] {
			let found = first_leftover(&Parser::Json, &listed, "");
			assert_eq!(found, Some(item.clone()), "{listed}");
		}
	}
}

#[test]
fn clean_file_of_a_json_list_leaves_nothing() {
	for item in [
		r#"{"file":"src/b.py","messages":[]}"#,
		r#"{"filePath":"src/b.js","messages":[],"suppressedMessages":[],"errorCount":0,"fatalErrorCount":0,"warningCount":0,"usedDeprecatedRules":[{"ruleId":"semi","replacedBy":["new"]}]}"#,
		r#"{"source":"/home/a b/b.css","deprecations":[],"errored":false,"parseErrors":[],"warnings":[]}"#,
		r#"{"path":"src/b.py","issues":[],"status":"passed","ok":true,"error":null,"output":""}"#,
		r#"{"path":"src/b.py","issues":[],"timedOut":false,"statistic":{"source_chars":120,"duration":0.5,"timing":{}}}"#,
	] {
		let listed = format!("[{JSON},{item}]");
		assert_eq!(first_leftover(&Parser::Json, &listed, ""), None, "{listed}");
	}
}

#[test]
fn trouble_of_a_json_report_counts_beside_a_finding_too() {
	let crashed = r#"{"file":"src/b.py","messages":[],"status":"crashed"}"#;
	let finding = r#"{"line":1,"message":"bad"}"#;
	for document in [
		format!(r#"{{"files":[{JSON},{crashed}]}}"#),
		format!(r#"{{"report":{{"files":[{crashed},{JSON}]}}}}"#),
		format!(r#"[{{"file":"gen/a.py","messages":[{finding}],"timedOut":true}}]"#),
		format!(r#"{{"file":"gen/a.py","messages":[{finding}],"status":"timed out"}}"#),
		format!(r#"{{"files":[{JSON}],"complete":false}}"#),
		format!(r#"{{"files":[{JSON}],"summary":{{"is_truncated":true}}}}"#),
	] {
		assert!(
			first_leftover(&Parser::Json, &document, "").is_some(),
			"{document}"
		);
	}
	for document in [
		format!(r#"{{"files":[{JSON},{{"path":"src/b.py","offenses":[]}}],"version":"1"}}"#),
		format!(r#"[{{"file":"gen/a.py","messages":[{finding}],"errored":true,"status":"failed"}}]"#),
		format!(r#"{{"files":[{JSON}],"timedOut":false,"complete":true}}"#),
		r#"[{"filePath":"gen/a.js","messages":[{"fatal":true,"line":1,"message":"bad"}],"fatalErrorCount":1}]"#.to_owned(),
	] {
		assert_eq!(first_leftover(&Parser::Json, &document, ""), None, "{document}");
	}
}

#[test]
fn json_document_with_nothing_to_tell_leaves_nothing() {
	for document in ["{}", "[]", r#"{"error":1,"file":{"bad":1}}"#] {
		for stdout in [
			format!("{JSON}\n{document}\n"),
			format!("{document}\n{JSON}\n"),
		] {
			assert_eq!(first_leftover(&Parser::Json, &stdout, ""), None, "{stdout}");
		}
	}
	let clean_file = r#"[{"filePath":"src/b.js","messages":[]},{"filePath":"gen/a.js","messages":[{"line":1,"message":"bad","severity":2}]}]"#;
	assert_eq!(first_leftover(&Parser::Json, clean_file, ""), None);
}

#[test]
fn long_document_is_shown_in_1_short_line() {
	let document = format!("{{\n\t\"fatal\": \"{long}\"\n}}\n", long = "x".repeat(900));
	let shown = first_leftover(&Parser::Json, &format!("{JSON}\n{document}"), "").unwrap();
	assert!(shown.starts_with("{ \"fatal\": \"xxx"), "{shown}");
	assert!(shown.ends_with("xxx .."), "{shown}");
	assert_eq!(shown.lines().count(), 1);
	assert!(shown.len() < 210, "{shown}");
}
