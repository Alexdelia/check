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
