use crate::diagnostic_block::{Margin, block_list};

#[test]
fn block_ends_at_the_next_header_or_status() {
	let text = "noise\nerror: one\n  body\nwarning[w1]: two\n    Checking x v1\nafter";
	let block_list = block_list(text, Margin::None);
	assert_eq!(block_list.len(), 2);
	assert_eq!(block_list[0].message, "one");
	assert_eq!(block_list[0].body, ["  body"]);
	assert_eq!(block_list[1].code, Some("w1"));
	assert_eq!(block_list[1].body, [""; 0]);
}

#[test]
fn indented_header_is_a_choice() {
	let text = "  Error: one\n    at a.toml:2:5";
	assert!(block_list(text, Margin::None).is_empty());
	let found = &block_list(text, Margin::Indented)[0];
	assert!(found.is_located());
	assert_eq!(found.finding().place(), "a.toml:2:5");
}

#[test]
fn lint_name_and_help_are_read_from_the_body() {
	let text = "warning: odd\n --> a.rs:1\n  |\n  = note: `#[warn(unused_imports)]` on by default\nhelp: drop it";
	let finding = block_list(text, Margin::None)[0].finding();
	assert_eq!(finding.code.as_deref(), Some("unused_imports"));
	assert_eq!(finding.detail.as_deref(), Some("drop it"));
	assert_eq!(finding.place(), "a.rs:1");
}

#[test]
fn indented_text_that_is_no_status_stays_in_the_block() {
	let text = "error: one\n  Permission denied (os error 13)\n  Connection refused\n  Running the generator\n    Finished `dev` profile\n  after";
	assert_eq!(
		block_list(text, Margin::None)[0].body,
		[
			"  Permission denied (os error 13)",
			"  Connection refused",
			"  Running the generator"
		]
	);
}
