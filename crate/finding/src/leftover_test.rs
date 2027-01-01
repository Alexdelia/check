use crate::{Parser, ToolText, leftover};

const FOUND: &str = "gen/a.py:1: error: bad\n";
const PATTERN: &str = r"^(?P<path>\S+) is bad$";
const TYPED: &str = "[{\"code\":\"F401\",\"filename\":\"gen/a.py\",\"location\":{\"column\":1,\"row\":1},\"message\":\"unused\"}]\n";

fn first_leftover(parser: &Parser, stdout: &str, stderr: &str) -> Option<String> {
	leftover(parser, &ToolText::new(stdout.into(), stderr.into()))
}

#[test]
fn line_without_a_finding_is_left_over() {
	for line in [
		"src/b.py: error: Source file found twice under different module names",
		"src/b.py:2:1 - bad thing",
		"src/b.py:2 bad thing here",
		"src/b.py(2): error bad",
		"would reformat src/b.py",
		"FAILED src/b.py",
		"src/b.py needs work",
		"3 problems found",
		"Traceback (most recent call last):",
		"Killed",
		"Segmentation fault (core dumped)",
		"Found 1 error in 1 file (errors prevented further checking)",
		"Found 2 errors in 1 file (checked 2 source files)",
		"2 errors, 0 warnings, 0 informations",
		"mypy: can't read file 'src/b.py': Permission denied",
	] {
		for (stdout, stderr) in [
			(format!("{FOUND}{line}\n"), String::new()),
			(format!("{line}\n{FOUND}"), String::new()),
			(FOUND.to_owned(), format!("{line}\n")),
		] {
			assert_eq!(
				first_leftover(&Parser::Gcc, &stdout, &stderr).as_deref(),
				Some(line),
				"{stdout}{stderr}"
			);
		}
	}
}

#[test]
fn findings_notes_and_a_right_sum_leave_nothing() {
	for after in [
		"",
		"\n  \n",
		"gen/a.py:2: note: see above\n",
		"Found 1 error in 1 file (checked 2 source files)\n",
		"Found 1 error.\n",
		"1 problem found\n",
		"1 error, 0 warnings, 0 informations \n",
		"gen/a.py:2: warning: old\n2 problems\n",
		"gen/a.py:2: warning: old\n1 error, 1 warning, 0 informations\n",
	] {
		assert_eq!(
			first_leftover(&Parser::Gcc, &format!("{FOUND}{after}"), ""),
			None,
			"{after}"
		);
	}
}

#[test]
fn every_kind_of_parser_tells_what_it_did_not_read() {
	let json = "{\"path\": \"gen/a.py\", \"line\": 1, \"message\": \"bad\"}\n";
	let github = "::error file=gen/a.py,line=1::bad\n";
	let pattern = Parser::Pattern(PATTERN.to_owned());
	for (parser, found) in [
		(Parser::Github, github),
		(Parser::Json, json),
		(Parser::PathList, "gen/a.py\n"),
		(Parser::Ruff, TYPED),
		(pattern, "gen/a.py is bad\n"),
	] {
		assert_eq!(first_leftover(&parser, found, ""), None, "{parser:?}");
		assert_eq!(
			first_leftover(&parser, found, "Killed\n").as_deref(),
			Some("Killed"),
			"{parser:?}"
		);
		if parser != Parser::PathList {
			assert_eq!(
				first_leftover(&parser, &format!("{found}Killed\n"), "").as_deref(),
				Some("Killed"),
				"{parser:?}"
			);
		}
	}
	for parser in [Parser::Guess, Parser::Raw] {
		assert_eq!(
			first_leftover(&parser, FOUND, "").as_deref(),
			Some(FOUND.trim()),
			"{parser:?}"
		);
	}
}

#[test]
fn json_report_with_an_unclear_part_is_left_over() {
	let unclear = r#"{"message":"cannot read src/b.py"}"#;
	let report = format!(r#"[{unclear},{{"file":"gen/a.py","line":3,"message":"bad"}}]"#);
	assert_eq!(
		first_leftover(&Parser::Json, &report, "").as_deref(),
		Some(unclear)
	);
}
