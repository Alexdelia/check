use crate::Parser;
use crate::test_support::{parse_stdout, sample, view};

const NO_PLACE: &str = "its JSON report has no place check knows";

fn read(text: &str) -> Vec<String> {
	let parsed = parse_stdout(&Parser::Json, text.as_bytes());
	assert_eq!(parsed.refusal, None, "{text}");
	view(&parsed)
}

fn refusal(text: &str) -> Option<String> {
	parse_stdout(&Parser::Json, text.as_bytes()).refusal
}

#[test]
fn report_of_trivy_is_read() {
	assert_eq!(
		view(&parse_stdout(&Parser::Json, sample::TRIVY_JSON)),
		[
			"error Dockerfile:1 Specify a tag in the 'FROM' statement for image 'ubuntu' [DS-0001]",
			"error Dockerfile Specify at least 1 USER command in Dockerfile with non-root user as argument [DS-0002]",
		]
	);
}

#[test]
fn report_of_checkov_is_read() {
	assert_eq!(
		view(&parse_stdout(&Parser::Json, sample::CHECKOV_JSON)),
		[
			"error Dockerfile:1 Ensure the base image uses a non latest version tag [CKV_DOCKER_7]",
			"error Dockerfile:1 Ensure that HEALTHCHECK instructions have been added to container images [CKV_DOCKER_2]",
		]
	);
}

#[test]
fn path_with_any_message_counts() {
	for (text, told) in [
		(
			r#"{"path":"src/a.py","extra":{"message":"eval is dangerous","severity":"ERROR"}}"#,
			"error src/a.py eval is dangerous [-]",
		),
		(
			r#"[{"file":"src/a.py","status":"failed"}]"#,
			"error src/a.py failed [-]",
		),
		(
			r#"[{"file":"src/a.py","text":"not formatted"}]"#,
			"error src/a.py not formatted [-]",
		),
		(
			r#"[{"file":"src/a.py","title":"Bad thing"}]"#,
			"error src/a.py Bad thing [-]",
		),
		(
			r#"[{"target":"src/a.py","line":3,"message":"bad thing"}]"#,
			"error src/a.py:3 bad thing [-]",
		),
		(
			"\u{FEFF}[{\"file\":\"src/a.py\",\"line\":3,\"message\":\"bad\"}]",
			"error src/a.py:3 bad [-]",
		),
	] {
		assert_eq!(read(text), [told], "{text}");
	}
}

#[test]
fn path_may_be_told_in_many_ways() {
	for (text, told) in [
		(
			r#"result: {"file":"src/a.py","line":3,"message":"bad"}"#,
			"error src/a.py:3 bad [-]",
		),
		(
			r#"[{"check_name":"yaml[indentation]","description":"Wrong indentation","severity":"major","location":{"path":"play.yml","lines":{"begin":3}}}]"#,
			"error play.yml:3 Wrong indentation [yaml[indentation]]",
		),
		(
			r#"{"src/a.py":{"errors":["bad thing"]}}"#,
			"error src/a.py bad thing [-]",
		),
		(
			r#"{"path":"src/a.py","problems":[{"text":"bad thing"}]}"#,
			"error src/a.py bad thing [-]",
		),
		(
			r#"[{"file":"src/a.py","problem":"Bad thing","id":"E1"}]"#,
			"error src/a.py Bad thing [E1]",
		),
		(
			r#"[{"Filename":"a.yaml","Level":"Error","Message":"odd","Id":"3970a8ba-4adf-43ed-1394-fb3b6f760401","Rule":{"Id":"E3002"}}]"#,
			"error a.yaml odd [E3002]",
		),
	] {
		assert_eq!(read(text), [told], "{text}");
	}
}

#[test]
fn failure_without_a_path_counts() {
	for (text, told) in [
		(r#"{"success":false}"#, "error  failed [-]"),
		(
			r#"{"jobs":[{"name":"build","status":"failed"},{"name":"test","status":"ok"}]}"#,
			"error  build: failed [-]",
		),
		(
			r#"{"error":"cannot open the configuration"}"#,
			"error  cannot open the configuration [-]",
		),
		(
			r#"[{"level":"warning","message":"odd thing"}]"#,
			"warning  odd thing [-]",
		),
		(
			r#"{"summary":{"status":"failed"},"list":[{"level":"warning","file":"a.py","message":"odd"}]}"#,
			"error  failed [-]\nwarning a.py odd [-]",
		),
	] {
		assert_eq!(read(text).join("\n"), told, "{text}");
	}
}

#[test]
fn summary_of_told_failures_is_no_finding_of_its_own() {
	assert_eq!(
		read(
			r#"{"summary":{"status":"failed"},"list":[{"file":"a.py","status":"failed","message":"odd"}]}"#
		),
		["error a.py odd [-]"]
	);
}

#[test]
fn report_of_a_pass_is_silent() {
	for text in [
		r#"{"success":true,"message":"All good","errors":[]}"#,
		r#"[{"file":"a.py","line":3,"status":"passed","message":"ran"}]"#,
		r#"[{"file":"a.py","status":"modified"}]"#,
		r#"{"rules":[{"id":"x","description":"odd","severity":"error"}],"results":[]}"#,
		r#"{"a.py":["b.py","c.py"],"total":3}"#,
		r#"{"level":"info","message":"done"}"#,
		r#"{"issues":[{"level":"info","message":"done"}]}"#,
	] {
		assert_eq!(read(text), [""; 0], "{text}");
	}
}

#[test]
fn strongest_severity_wins() {
	for text in [
		r#"{"type":"refactor","severity":"error","file":"a.py","line":5,"message":"y"}"#,
		r#"{"severity":"error","type":"refactor","file":"a.py","line":5,"message":"y"}"#,
		r#"{"severity":"low","status":"failed","file":"a.py","line":5,"message":"y"}"#,
	] {
		assert_eq!(read(text), ["error a.py:5 y [-]"], "{text}");
	}
}

#[test]
fn report_with_findings_nobody_can_read_is_refused() {
	for text in [
		r#"{"src/a.py":["line 3: bad thing"]}"#,
		r#"[{"message":"bad thing"}]"#,
		r#"{"issues":[{"what":"bad thing"}]}"#,
		"result: {\n\t\"file\": \"a.py\"\n}",
	] {
		assert_eq!(refusal(text).as_deref(), Some(NO_PLACE), "{text}");
	}
	assert_eq!(
		refusal(r#"[{"message":"bad"},{"file":"a.py","line":3,"message":"bad"}]"#),
		None
	);
}
