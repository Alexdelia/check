use crate::Finding;
use crate::replacement::{Replacement, describe};

fn described(action: &str, text: &str, path: Option<&str>, end: (u32, u32)) -> String {
	let replacement = Replacement {
		end,
		path,
		start: (2, 5),
		text,
	};
	describe(action, &[replacement], &Finding::error("x").at("a.rs"))
}

#[test]
fn change_is_named_with_its_place() {
	assert_eq!(described("", "new", None, (2, 5)), "at 2:5 insert `new`");
	assert_eq!(
		described("", "new", None, (2, 7)),
		"replace 2:5-2:7 with `new`"
	);
	assert_eq!(
		described("remove it", "", None, (2, 7)),
		"remove it: delete 2:5-2:7"
	);
	assert_eq!(
		described("add", "#[x]\n", None, (2, 5)),
		"add: at 2:5 insert `#[x]`"
	);
}

#[test]
fn long_text_goes_below() {
	assert_eq!(
		described("fix", "a\nb\n", None, (3, 1)),
		"fix: replace 2:5-3:1 with:\na\nb\n"
	);
}

#[test]
fn only_another_file_is_named() {
	assert_eq!(
		described("", "n", Some("a.rs"), (2, 5)),
		"at 2:5 insert `n`"
	);
	assert_eq!(
		described("", "n", Some("b.rs"), (2, 5)),
		"at b.rs:2:5 insert `n`"
	);
}

#[test]
fn action_alone_and_nothing() {
	assert_eq!(describe("do it", &[], &Finding::error("x")), "do it");
	assert_eq!(describe("", &[], &Finding::error("x")), "");
}

#[test]
fn inserted_newline_is_named() {
	assert_eq!(
		described("add", "\n", None, (2, 5)),
		"add: at 2:5 insert a newline"
	);
	assert_eq!(
		described("", "\r\n", None, (2, 5)),
		"at 2:5 insert a newline"
	);
	assert_eq!(
		described("", "\n\n", None, (4, 1)),
		"replace 2:5-4:1 with 2 newlines"
	);
}
