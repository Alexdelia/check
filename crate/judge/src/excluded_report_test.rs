use capture::{Captured, StepEnd};
use finding::Parser;
use verdict::{Judgment, Subject};

use crate::test_support::{Bench, FakeTool, check_of};

const JSON: &str = r#"{"path":"gen/a.py","line":1,"message":"bad"}"#;
const LOG: &str = r#"{"level":"error","msg":"cannot read src/b.py"}"#;
const OWN: &str =
	"[check.tool]\ncommand = [\"tool\"]\nmarker = \"p\"\ninput = [\"**\"]\nexclude = [\"gen/\"]\n";
const RUFF: &str =
	r#"[{"code":"F401","filename":"gen/a.py","location":{"column":1,"row":1},"message":"unused"}]"#;

fn judged(parser: Parser, stdout: &str, stderr: &str) -> Judgment {
	let mut bench = Bench::new(&["tool"], vec![Subject::Directory("".into())]);
	bench.check = check_of(OWN);
	bench.check.folder_set = ["".into()].into();
	bench.command.finding_exit_list = vec![1_i32];
	bench.command.parser = parser;
	bench.write("gen/a.py", "");
	bench.judge(&FakeTool::new(|_| {
		StepEnd::Ran(Captured {
			code: Some(1_i32),
			stderr: stderr.as_bytes().to_vec(),
			stdout: stdout.as_bytes().to_vec(),
		})
	}))
}

fn sarif(more: &str) -> String {
	format!(
		r#"{{"version":"2.1.0","runs":[{{"results":[{{"level":"error","message":{{"text":"bad"}},"locations":[{{"physicalLocation":{{"artifactLocation":{{"uri":"gen/a.py"}}}}}}]}}]{more}}}]}}"#
	)
}

#[test]
fn finding_outside_of_the_project_is_never_excluded() {
	for path in [
		"/opt/gen/a.h",
		"../gen/a.h",
		"gen/../../gen/a.h",
		"src/gen/a.h",
	] {
		let line = format!("{path}:3: error: broken header\n");
		for stdout in [line.clone(), format!("gen/a.py:1: error: bad\n{line}")] {
			assert!(!judged(Parser::Gcc, &stdout, "").passed(), "{stdout}");
		}
	}
	for path in ["gen/a.py", "./gen/a.py", "src/../gen/a.py"] {
		let line = format!("{path}:3: error: bad\n");
		assert!(judged(Parser::Gcc, &line, "").passed(), "{line}");
	}
}

#[test]
fn document_that_is_no_report_fails_beside_an_excluded_finding() {
	for (parser, report) in [
		(Parser::Json, JSON),
		(Parser::Ruff, RUFF),
		(Parser::Sarif, &sarif("")),
	] {
		assert!(judged(parser.clone(), report, "").passed(), "{report}");
		for document in [
			LOG,
			r#"{"error":"cannot read src/b.py"}"#,
			r#"{"failed":["src/b.py"]}"#,
			r#"{"fatal":"cannot read src/b.py"}"#,
			r#"{"level":"fatal","msg":"cannot read src/b.py"}"#,
			r#"{"status":"incomplete"}"#,
			r#"{"type":"crash","reason":"out of memory"}"#,
		] {
			let after = format!("{report}\n{document}\n");
			for (stdout, stderr) in [(after.as_str(), ""), (report, document)] {
				let judgment = judged(parser.clone(), stdout, stderr);
				assert!(!judgment.passed(), "{parser:?} {stdout} {stderr}");
			}
		}
	}
}

#[test]
fn sarif_of_a_tool_that_did_not_complete_fails() {
	for (more, told) in [
		(
			r#","invocations":[{"executionSuccessful":false}]"#,
			"the tool says that it did not complete",
		),
		(
			r#","invocations":[{"executionSuccessful":false,"toolExecutionNotifications":[{"level":"warning","message":{"text":"cannot read src/b.py"}}]}]"#,
			"cannot read src/b.py",
		),
	] {
		let judgment = judged(Parser::Sarif, &sarif(more), "");
		assert_eq!(judgment.failed_list.len(), 1, "{more}");
		assert_eq!(
			judgment.remark_list[0].message,
			format!(
				"tool: 1 finding in files that 'exclude' takes away, it fails for a line that is no finding: {told}"
			)
		);
	}
}
