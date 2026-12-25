use std::fmt::Write as _;
use std::fs;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};

use capture::{Call, StepEnd};
use setting::FileArgument;
use verdict::{JudgeEnd, Judgment, Subject};

use crate::test_support::{Bench, FakeTool, ran};

const CONFIG: &str = "scan.toml";

fn bench(name_list: &[&str]) -> Bench {
	let mut bench = Bench::of_file(&["scan", "--config={root}/scan.toml"], name_list);
	bench.command.file_argument = FileArgument::Folder;
	bench.command.config_name_list = vec![CONFIG.to_owned()];
	bench.command.finding_exit_list = vec![7_i32];
	bench
}

fn broken_message(judgment: &Judgment) -> &str {
	let JudgeEnd::Broken(breakage) = &judgment.end else {
		panic!("{judgment:#?}");
	};
	&breakage.message
}

fn content_list(folder: &Path, inside: &Path) -> Vec<(PathBuf, String)> {
	let mut found = Vec::new();
	for entry in fs::read_dir(folder.join(inside)).unwrap() {
		let name = inside.join(entry.unwrap().file_name());
		let place = folder.join(&name);
		if place.is_dir() {
			found.extend(content_list(folder, &name));
		} else {
			found.push((name, fs::read_to_string(place).unwrap()));
		}
	}
	found.sort();
	found
}

fn scan(call: &Call) -> StepEnd {
	let target = call.argv().last().copied().unwrap();
	let mut output = String::new();
	for (name, content) in content_list(&call.directory().join(target), Path::new("")) {
		if content.contains("secret") {
			let path = Path::new(target).join(name);
			writeln!(output, "{path}:1: error: leak", path = path.display()).unwrap();
		}
	}
	ran(if output.is_empty() { 0 } else { 7 }, &output)
}

#[test]
fn batch_is_judged_on_a_copy_that_goes_away() {
	let bench = bench(&["a.txt", "sub/b.txt"]);
	bench.write("a.txt", "fine");
	bench.write("sub/b.txt", "secret");
	bench.write("sub/other.txt", "secret");
	bench.write(CONFIG, "rule");
	let tool = FakeTool::new(|call| {
		let root = call.directory();
		assert_ne!(root, bench.root());
		assert!(root.join(CONFIG).is_file());
		assert!(!root.join("sub/other.txt").exists());
		assert_eq!(
			call.argv()[1].to_string_lossy(),
			format!("--config={root}/scan.toml", root = root.display())
		);
		scan(call)
	});
	let judgment = bench.judge(&tool);
	assert_eq!(judgment.end, JudgeEnd::Judged);
	assert_eq!(
		judgment.passed_list,
		[Subject::File(PathBuf::from("a.txt"))]
	);
	assert_eq!(judgment.failed_list.len(), 1);
	assert_eq!(
		judgment.failed_list[0].failure.finding_list[0]
			.path
			.as_deref(),
		Some(Path::new("sub/b.txt"))
	);
	assert!(judgment.text.contains("\non a copy of a.txt sub/b.txt\n"));
	assert_eq!(fs::read_dir(bench.scratch()).unwrap().count(), 0);
}

#[test]
fn finding_in_a_copied_configuration_is_not_a_failure_of_the_batch() {
	let bench = bench(&["a.txt"]);
	bench.write("a.txt", "fine");
	bench.write(CONFIG, "secret");
	assert!(bench.judge(&FakeTool::new(scan)).passed());
	bench.write("a.txt", "secret");
	let judgment = bench.judge(&FakeTool::new(scan));
	assert_eq!(judgment.passed_list, []);
	assert_eq!(judgment.failed_list[0].failure.finding_list.len(), 1);
}

#[test]
fn configuration_in_the_batch_is_judged() {
	let bench = bench(&["a.txt", CONFIG]);
	bench.write("a.txt", "fine");
	bench.write(CONFIG, "secret");
	let judgment = bench.judge(&FakeTool::new(scan));
	assert_eq!(judgment.failed_list.len(), 1);
	assert_eq!(
		judgment.failed_list[0].subject,
		Subject::File(PathBuf::from(CONFIG))
	);
}

#[test]
fn files_outside_of_the_folder_of_the_check_are_judged() {
	let bench = bench(&["a.txt", "part/b.txt"]).directory("part");
	bench.write("a.txt", "secret");
	bench.write("part/b.txt", "fine");
	let judgment = bench.judge(&FakeTool::new(scan));
	assert_eq!(judgment.failed_list.len(), 1);
	assert_eq!(
		judgment.failed_list[0].subject,
		Subject::File(PathBuf::from("a.txt"))
	);
	assert_eq!(
		judgment.passed_list,
		[Subject::File(PathBuf::from("part/b.txt"))]
	);
}

#[test]
fn symlink_is_judged_by_its_own_content() {
	let bench = bench(&["link"]);
	bench.write("elsewhere", "secret");
	symlink("elsewhere", bench.root().join("link")).unwrap();
	assert!(bench.judge(&FakeTool::new(scan)).passed());
}

#[test]
fn file_that_cannot_be_copied_is_broken() {
	let judgment = bench(&["gone.txt"]).judge(&FakeTool::new(scan));
	assert!(broken_message(&judgment).starts_with("cannot copy gone.txt: "));
	assert_eq!(judgment.passed_list, []);
	let outside = bench(&["../x"]).judge(&FakeTool::new(scan));
	assert_eq!(
		broken_message(&outside),
		"cannot copy ../x: it is not in the project"
	);
}
