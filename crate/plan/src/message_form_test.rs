use crate::message_form::chosen_comment;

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
