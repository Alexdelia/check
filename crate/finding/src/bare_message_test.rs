use crate::bare_message;

#[test]
fn error_word_of_the_tool_is_cut_once() {
	for (line, message) in [
		("error: no such flake", "no such flake"),
		("  Error:  no such flake ", "no such flake"),
		("error: error: twice", "error: twice"),
		("errors: 3", "errors: 3"),
		("error:", "error:"),
		("\u{e9}rror: x", "\u{e9}rror: x"),
		("", ""),
	] {
		assert_eq!(bare_message(line), message, "{line:?}");
	}
}
