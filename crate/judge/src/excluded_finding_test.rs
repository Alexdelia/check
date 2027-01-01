use std::path::{Path, PathBuf};

use capture::{Captured, StepEnd};
use finding::Parser;
use verdict::{JudgeEnd, Judgment, Subject};

use crate::test_support::{Bench, FakeTool, check_of};

const FOUND: &str = "gen/a.py:1: error: bad\n";
const OWN: &str =
	"[check.tool]\ncommand = [\"tool\"]\nmarker = \"p\"\ninput = [\"**\"]\nexclude = [\"gen/\"]\n";
const PROJECT: [&str; 2] = ["gen/a.py", "src/b.py"];
const RUFF: &str = "[{\"code\":\"F401\",\"filename\":\"gen/a.py\",\"location\":{\"column\":1,\"row\":1},\"message\":\"unused\"}]\n";
const TYPO: &str = "{\"type\":\"typo\",\"path\":\"gen/a.py\",\"line_num\":1,\"byte_offset\":0,\"typo\":\"teh\",\"corrections\":[\"the\"]}\n";

fn bench(setting: &str, parser: Parser) -> Bench {
	let mut bench = Bench::new(&["tool"], vec![Subject::Directory(PathBuf::new())]);
	bench.check = check_of(setting);
	bench.check.folder_set = [PathBuf::new()].into();
	bench.command.finding_exit_list = vec![1_i32];
	bench.command.parser = parser;
	for name in PROJECT {
		bench.write(name, "");
	}
	bench.project_list = PROJECT.map(PathBuf::from).to_vec();
	bench
}

fn judged(bench: &Bench, code: i32, stdout: &str, stderr: &str) -> Judgment {
	bench.judge(&FakeTool::new(|_| {
		StepEnd::Ran(Captured {
			code: Some(code),
			stderr: stderr.as_bytes().to_vec(),
			stdout: stdout.as_bytes().to_vec(),
		})
	}))
}

fn many() -> String {
	let line_list: Vec<String> = (1_i32..=1_200_i32)
		.map(|line| format!("gen/a.py:{line}: error: bad"))
		.collect();
	line_list.join("\n")
}

fn told(judgment: &Judgment) -> Vec<&str> {
	judgment
		.remark_list
		.iter()
		.map(|remark| remark.message.as_str())
		.collect()
}

#[test]
fn findings_in_excluded_files_alone_pass() {
	let many = many();
	for (parser, stdout, count) in [
		(Parser::Gcc, FOUND, 1),
		(
			Parser::Gcc,
			"gen/a.py:1: error: bad\nFound 1 error in 1 file (checked 2 source files)\n",
			1,
		),
		(Parser::Gcc, many.as_str(), 1_200),
		(Parser::Ruff, RUFF, 1),
		(Parser::Typos, TYPO, 1),
	] {
		let judgment = judged(&bench(OWN, parser), 1, stdout, "");
		assert!(judgment.passed(), "{stdout:.200} {judgment:#?}");
		assert_eq!(
			judgment.left_out_map[&Subject::Directory(PathBuf::new())].len(),
			count
		);
		let noun = if count == 1 { "finding" } else { "findings" };
		assert_eq!(
			told(&judgment),
			[format!(
				"tool: {count} {noun} in files that 'exclude' takes away"
			)]
		);
	}
}

#[test]
fn line_that_is_no_finding_fails_beside_excluded_ones() {
	let many = many();
	for (before, line) in [
		(
			FOUND,
			"src/b.py: error: Source file found twice under different module names",
		),
		(FOUND, "src/b.py:2:1 - bad thing"),
		(FOUND, "src/b.py:2 bad thing here"),
		(FOUND, "src/b.py(2): error bad"),
		(FOUND, "would reformat src/b.py"),
		(FOUND, "FAILED src/b.py"),
		(FOUND, "src/b.py needs work"),
		(FOUND, "src/b.py: unused section"),
		(FOUND, "mypy: can't read file 'src/b.py': Permission denied"),
		(FOUND, "3 problems found"),
		(FOUND, "Traceback (most recent call last):"),
		(FOUND, "Killed"),
		(FOUND, "error: the plugin crashed"),
		(many.as_str(), "src/b: error: cannot be read"),
	] {
		let told_text = format!("{before}\n{line}\n");
		for (stdout, stderr) in [(told_text.as_str(), ""), (before, line)] {
			let judgment = judged(&bench(OWN, Parser::Gcc), 1, stdout, stderr);
			assert_eq!(judgment.end, JudgeEnd::Judged);
			assert_eq!(judgment.failed_list.len(), 1, "{line}");
			let count = before.lines().count();
			let noun = if count == 1 { "finding" } else { "findings" };
			assert_eq!(
				told(&judgment),
				[format!(
					"tool: {count} {noun} in files that 'exclude' takes away, it fails for a line that is no finding: {line}"
				)]
			);
		}
	}
}

#[test]
fn text_around_a_typed_report_fails_beside_excluded_findings() {
	for (parser, report) in [(Parser::Ruff, RUFF), (Parser::Typos, TYPO)] {
		for line in [
			"Killed",
			"Traceback (most recent call last):",
			"panicked at x",
		] {
			let after = format!("{report}{line}\n");
			let before = format!("{line}\n{report}");
			for (stdout, stderr) in [(after.as_str(), ""), (&before, ""), (report, line)] {
				let judgment = judged(&bench(OWN, parser.clone()), 1, stdout, stderr);
				assert_eq!(judgment.failed_list.len(), 1, "{parser:?} {stdout}{stderr}");
			}
		}
	}
}

#[test]
fn exit_that_says_nothing_of_findings_fails() {
	let stopped = "gen/a.py:1: error: invalid syntax  [syntax]\nFound 1 error in 1 file (errors prevented further checking)\n";
	let mut declared = bench(OWN, Parser::Gcc);
	for (code, text) in [(2_i32, stopped), (2_i32, FOUND), (1_i32, stopped)] {
		let judgment = judged(&declared, code, text, "");
		assert!(!judgment.passed(), "{code} {text}");
	}
	declared.command.finding_exit_list = Vec::new();
	let judgment = judged(&declared, 2, FOUND, "");
	assert_eq!(judgment.failed_list.len(), 1);
	assert_eq!(
		told(&judgment),
		["tool: 1 finding in files that 'exclude' takes away, exit code 2 fails all the same"]
	);
	assert_eq!(
		judgment.remark_list[0].help.as_deref(),
		Some(
			"[check.tool] finding_exit = [2] lets them pass, if the tool ends with 2 only when it judged everything"
		)
	);
}

#[test]
fn only_the_exclude_of_the_check_lets_a_finding_pass() {
	let own = OWN.replace("exclude = [\"gen/\"]\n", "");
	let above = format!("exclude = [\"gen/\"]\n{own}");
	let given = bench(&above, Parser::Gcc);
	assert!(given.check.file.leaves_out(Path::new("gen/a.py")));
	let judgment = judged(&given, 1, FOUND, "");
	assert_eq!(judgment.failed_list.len(), 1);
	assert_eq!(told(&judgment), [""; 0]);
}
