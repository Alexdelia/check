use crate::test_support::{assert_accepted, report};
use crate::{CommitMessage, Convention, Policy};

const PATH: &str = ".git/COMMIT_EDITMSG";
const PATTERN: &str = "^(feat|fix)(\\([a-z]+\\))?: [a-z`]";

fn rule() -> CommitMessage {
	CommitMessage {
		ascii: true,
		body: false,
		convention: None,
		limit: 20,
		pattern: Some(PATTERN.to_owned()),
	}
}

fn strict() -> Policy {
	Policy::CommitMessage(rule())
}

#[test]
fn commit_message_accepts_a_subject_with_trailers() {
	assert_accepted(
		&strict(),
		PATH,
		&[
			"feat: x",
			"feat(ui): x\n",
			"feat: x\r\n",
			"\n\nfeat: x\n\n\n",
			"feat: x\n\nAssisted-by: y\n",
			"feat: x\n\nAssisted-by: y\n  continued\nCo-authored-by: Ren\u{e9} <a@b>\n",
			"feat: x\n\nAssisted-by: y\n\tcontinued\n",
			"feat: x\n\nAssisted-by: y\n\nSigned-off-by: z\n",
		],
	);
}

#[test]
fn commit_message_ignores_what_git_ignores() {
	assert_accepted(
		&strict(),
		PATH,
		&[
			"# please enter\nfeat: x\n# On branch main\n#\n",
			"feat: x\n# ------------------------ >8 ------------------------\n# below\ndiff --git a b\n+body\n",
		],
	);
}

#[test]
fn commit_message_refuses_an_empty_message() {
	for content in [
		"",
		"\n \n",
		"# only a comment\n",
		"# ------------------------ >8 ------------------------\nfeat: x\n",
	] {
		assert_eq!(
			report(&strict(), PATH, content),
			["1: empty commit message"],
			"{content}"
		);
	}
}

#[test]
fn commit_message_refuses_a_bad_subject() {
	assert_eq!(
		report(&strict(), PATH, "# a\nfeat: 456789012345678901\n"),
		[
			"2: subject of 24 characters, limit 20".to_owned(),
			format!("2: subject does not match `{PATTERN}`")
		]
	);
	assert_eq!(
		report(&strict(), PATH, "fix: n \u{2192}\n"),
		["1:8: non-ASCII character U+2192 in subject"]
	);
	assert_accepted(&strict(), PATH, &["fix: x78901234567890"]);
}

#[test]
fn commit_message_counts_characters_and_allows_them_without_ascii() {
	let policy = Policy::CommitMessage(CommitMessage {
		ascii: false,
		limit: 7,
		pattern: None,
		..rule()
	});
	assert_accepted(
		&policy,
		PATH,
		&["\u{e9}\u{e9}\u{e9}\u{e9}\u{e9}\u{e9}\u{e9}\n"],
	);
	assert_eq!(
		report(
			&policy,
			PATH,
			"\u{e9}\u{e9}\u{e9}\u{e9}\u{e9}\u{e9}\u{e9}\u{e9}\n"
		),
		["1: subject of 8 characters, limit 7"]
	);
}

#[test]
fn commit_message_refuses_a_body() {
	let body = "commit body, keep only the subject and trailers";
	for (content, line) in [
		("feat: x\n\nwhy it changed\n", "3"),
		("feat: x\n\nsee https://x.y\nAssisted-by: y\n", "3"),
		("feat: x\n\nhttps://x.y\n", "3"),
		("feat: x\n\nAssisted-by: y\nmore\n", "4"),
		("feat: x\n\n continued\n", "3"),
		("feat: x\n\nAssisted-by: y\n\n continued\n", "5"),
		("feat: x\n\n: y\n", "3"),
	] {
		assert_eq!(
			report(&strict(), PATH, content),
			[format!("{line}: {body}")],
			"{content}"
		);
	}
	for content in ["feat: x\nmore\n", "feat: x\nAssisted-by: y\n"] {
		assert_eq!(
			report(&strict(), PATH, content),
			["2: no empty line below the first line"],
			"{content}"
		);
	}
}

#[test]
fn commit_message_accepts_a_body_when_allowed() {
	let policy = Policy::CommitMessage(CommitMessage {
		body: true,
		..rule()
	});
	assert_accepted(&policy, PATH, &["feat: x\n\nwhy it \u{2192} changed\n"]);
	assert_eq!(
		report(&policy, PATH, "feat: x\nmore\n"),
		["2: no empty line below the first line"]
	);
}

#[test]
fn a_message_git_writes_itself_passes_every_rule() {
	let policy = Policy::CommitMessage(CommitMessage {
		convention: Some(Convention::default()),
		..rule()
	});
	assert_accepted(
		&policy,
		PATH,
		&[
			"Merge branch 'a-long-branch-name' into main\n\nConflicts\n",
			"Merge branches 'a' and '\u{e9}'\n\nbody\n",
			"Merge commit '0123456789'\n\nbody\n",
			"Merge pull request #12 from a/b\n\nTitle of it\n",
			"Merge remote-tracking branch 'origin/main' into next\n",
			"Merge tag 'v1' into next\n",
			"Revert \"feat: \u{e9}\"\n\nThis reverts commit abc.\n",
			"fixup! Other: x\n",
			"squash! Other: x\n\nmore\n",
			"amend! Other: x\n\nfeat: y\n",
			"Reapply \"feat: x\"\n",
		],
	);
	for content in [
		"Merged x\n",
		"Merge conflicts\n",
		"Merge branch rules\n",
		"Revert x\n",
		"fixup x\n",
	] {
		assert_eq!(report(&strict(), PATH, content).len(), 1, "{content}");
	}
}

#[test]
fn commit_message_names_an_invalid_pattern() {
	let policy = Policy::CommitMessage(CommitMessage {
		pattern: Some("a(".to_owned()),
		..rule()
	});
	assert_eq!(
		report(&policy, PATH, "feat: x\n"),
		["1: invalid regex: unclosed group"]
	);
}

#[test]
fn commit_message_that_is_not_utf8_is_refused() {
	assert_eq!(
		report(&strict(), PATH, b"fix: x\xff\n"),
		["1:7: invalid UTF-8 byte 0xFF in subject"]
	);
}
