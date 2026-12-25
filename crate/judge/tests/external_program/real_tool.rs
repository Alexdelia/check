use std::fs;
use std::path::Path;

use verdict::{JudgeEnd, Judgment};

use crate::project::{Project, failed_list, file};

fn assert_only_failed(judgment: &Judgment, bad: &[u8], good_list: &[&[u8]]) {
	assert_eq!(judgment.end, JudgeEnd::Judged, "{judgment:#?}");
	assert_eq!(failed_list(judgment), [file(bad)], "{judgment:#?}");
	assert!(judgment.failed_list[0].is_proven);
	let finding_list = &judgment.failed_list[0].failure.finding_list;
	assert!(finding_list[0].line.is_some());
	assert_eq!(
		judgment.failed_list[0].subject.path(),
		finding_list[0].path.as_deref()
	);
	let expected: Vec<_> = good_list.iter().copied().map(file).collect();
	assert_eq!(judgment.passed_list, expected);
}

fn broken(judgment: &Judgment) -> bool {
	matches!(judgment.end, JudgeEnd::Broken(_)) && judgment.passed_list.is_empty()
}

#[test]
fn typos() {
	let project = Project::new("[check.typos]\n");
	project.write("a.md", "a fine word\n");
	project.write("b.md", "this is teh end\n");
	project.write("part/c.md", "another one\n");
	let name_list: [&[u8]; 3] = [b"a.md", b"b.md", b"part/c.md"];
	assert_only_failed(
		&project.judge(&name_list),
		b"b.md",
		&[b"a.md", b"part/c.md"],
	);
	assert_eq!(project.repair(&name_list).end, JudgeEnd::Judged);
	assert_eq!(
		fs::read_to_string(project.root().join("b.md")).unwrap(),
		"this is the end\n"
	);
	assert!(project.judge(&name_list).passed());
	project.write("typos.toml", "[default\n");
	assert!(broken(&project.judge(&name_list)));
}

#[test]
fn shellcheck() {
	let project = Project::new("[check.shellcheck]\n");
	project.write("a b.sh", "#!/bin/sh\necho \"$HOME\"\n");
	project.write("-b.sh", "#!/bin/sh\necho $1\n");
	project.write("c.sh", "#!/bin/sh\ntrue\n");
	let judgment = project.judge(&[b"a b.sh", b"c.sh", b"-b.sh"]);
	assert_eq!(judgment.end, JudgeEnd::Judged, "{judgment:#?}");
	assert_eq!(failed_list(&judgment), [file(b"-b.sh")]);
	assert_eq!(
		judgment.failed_list[0].failure.finding_list[0]
			.path
			.as_deref(),
		Some(Path::new("-b.sh"))
	);
	assert_eq!(judgment.passed_list.len(), 2);
	assert!(project.judge(&[b"a b.sh", b"c.sh"]).passed());
	assert!(!project.judge(&[b"gone.sh"]).passed());
}

#[test]
fn statix_and_deadnix() {
	for (setting, bad) in [
		(
			"[check.statix]\n",
			"{ a = if true == true then 1 else 2; }\n",
		),
		("[check.deadnix]\n", "let unused = 1; in { }\n"),
	] {
		let project = Project::new(setting);
		project.write("a.nix", "{ a = 1; }\n");
		project.write("b.nix", bad);
		project.write("c.nix", "{ b = 2; }\n");
		let judgment = project.judge(&[b"a.nix", b"b.nix", b"c.nix"]);
		assert_only_failed(&judgment, b"b.nix", &[b"a.nix", b"c.nix"]);
		project.write("b.nix", "{ a = ; }\n");
		let unreadable = project.judge(&[b"b.nix"]);
		assert!(!unreadable.passed(), "{setting} {unreadable:#?}");
		assert_eq!(unreadable.passed_list, []);
	}
}
