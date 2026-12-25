use insta::assert_snapshot;
use ui::Fragment;
use ui::test_support::{catalog, theme_meaning};

use crate::{Message, THEME, message};

#[test]
fn text_of_a_tool_cannot_move_the_cursor() {
	let plain = Message {
		text: "a [2Jb c".to_owned(),
	};

	assert_eq!(message("a\u{1b}[2Jb\nc"), Fragment::from(plain));
}

#[test]
fn message_has_a_look_of_its_own() {
	theme_meaning(&THEME);
	assert_snapshot!(catalog(&THEME, &[("message", message("unused variable"))]));
}
