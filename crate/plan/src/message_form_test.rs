use crate::message_form::{chosen_comment, comment, holds_status};

#[test]
fn the_sign_git_chose_is_read_from_the_end_of_the_message() {
	let scissors = " ------------------------ >8 ------------------------\n";
	for (content, sign) in [
		(String::new(), "#"),
		("a\n\n# b\n".to_owned(), "#"),
		("#1 a\n\n; b\n;\n\n".to_owned(), ";"),
		("a\n- b".to_owned(), "#"),
		(["#1 a\n@", scissors, "@ b\ndiff\n+c\n"].concat(), "@"),
	] {
		assert_eq!(
			chosen_comment(content.as_bytes()),
			sign.as_bytes(),
			"{content}"
		);
	}
}

#[test]
fn the_last_setting_names_the_comment_sign() {
	let value = |name: &str, text: &str| (format!("core.comment{name}"), text.as_bytes().to_vec());
	let both = [value("string", "%"), value("char", ";")];
	assert_eq!(comment(&both, b""), b";");
	let turned = [value("char", ";"), value("string", "//")];
	assert_eq!(comment(&turned, b""), b"//");
	assert_eq!(comment(&[value("char", "Auto")], b"a\n\n@ b\n"), b"@");
	assert_eq!(comment(&[], b"a\n\n@ b\n"), b"#");
}

#[test]
fn the_comment_block_of_an_editor_ends_the_message() {
	for (content, holds) in [
		("a\n\n# Please enter\n#\n# On branch main\n#\n", true),
		("a\n\n# Please enter\n#\n# No changes\n", true),
		("a\n\n# title\n", false),
		("# a\n#\nb\n", false),
		("a\n#\n", false),
		("", false),
	] {
		assert_eq!(holds_status(content.as_bytes(), b"#"), holds, "{content}");
	}
	assert!(holds_status(b"a\n\n;; b\n;;\n;; c\n", b";;"));
}
