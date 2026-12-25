use crate::Parser;
use crate::test_support::{parse_both, view};

#[test]
fn output_is_only_text() {
	let parsed = parse_both(
		&Parser::Raw,
		b"a.c:1:2: error: x\n\x1b[1mb\x1b[0m\n",
		b"c\n\n",
	);
	assert_eq!(view(&parsed), [""; 0]);
	assert_eq!(parsed.text, "a.c:1:2: error: x\nb\nc");
}
