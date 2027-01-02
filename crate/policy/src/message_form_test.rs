use crate::test_support::stated_report;
use crate::{CommitMessage, FileState, MessageCleanup, MessageForm, Policy};

const SCISSORS: &str = " ------------------------ >8 ------------------------\n";

fn told(content: &str, form: MessageForm) -> Vec<String> {
	let policy = Policy::CommitMessage(CommitMessage {
		ascii: false,
		body: false,
		convention: None,
		limit: 10,
		pattern: None,
	});
	let state = FileState {
		message: form,
		..FileState::default()
	};
	stated_report(&policy, "a", content, &state)
}

fn form(cleanup: MessageCleanup, comment: &str, is_edited: bool) -> MessageForm {
	MessageForm {
		cleanup,
		comment: comment.as_bytes().to_vec(),
		is_edited,
	}
}

#[test]
fn a_comment_git_keeps_is_judged() {
	let space = || form(MessageCleanup::Space, "#", false);
	assert_eq!(told("\n#1 fix\n", space()), [""; 0]);
	assert_eq!(told("a\n\n# b\n", space()).len(), 1);
	assert_eq!(told("a\n\n# b\n", MessageForm::default()), [""; 0]);
}

#[test]
fn the_comment_sign_is_the_one_of_git() {
	let other = || form(MessageCleanup::Comment, ";", true);
	assert_eq!(told("; b\n#1 fix\n; c\n", other()), [""; 0]);
	assert_eq!(told(&["a\n;", SCISSORS, "b\n"].concat(), other()), [""; 0]);
	assert_eq!(
		told(&["a\n\n#", SCISSORS, "b\n"].concat(), other()).len(),
		1
	);
	assert_eq!(
		told("a\n\n// b\n", form(MessageCleanup::Comment, "//", true)),
		[""; 0]
	);
}

#[test]
fn scissors_cut_and_leave_comments() {
	let scissors = || form(MessageCleanup::Scissors, "#", true);
	assert_eq!(
		told(&["a\n#", SCISSORS, "b\n"].concat(), scissors()),
		[""; 0]
	);
	assert_eq!(told("#1 a\n", scissors()), [""; 0]);
	let unedited = form(MessageCleanup::Space, "#", false);
	assert_eq!(told(&["a\n\n#", SCISSORS].concat(), unedited).len(), 1);
}

#[test]
fn a_first_line_git_keeps_empty_is_told() {
	let nothing = form(MessageCleanup::Nothing, "#", false);
	assert_eq!(told("\na\n", nothing), ["1: the first line is empty"]);
}
