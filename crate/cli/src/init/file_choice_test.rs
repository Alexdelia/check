use toml::Table;

use super::file_choice::{file_choice, value_text};

#[test]
fn regex_is_written_word_for_word_and_read_back() {
	for (regex, wanted) in [
		(r"^src/.*\.py$", r"{ regex = '^src/.*\.py$' }"),
		("a\"b", "{ regex = 'a\"b' }"),
		("a'b\\.", "{ regex = '''a'b\\.''' }"),
		(
			"(?x)^(\n  a|\n\tb\n)$\n",
			"{ regex = '''\n(?x)^(\n  a|\n\tb\n)$\n''' }",
		),
		("\na", "{ regex = '''\n\na''' }"),
		("a\u{7}", "{ regex = \"a\\u0007\" }"),
		("a\r\nb", "{ regex = \"\"\"\na\\r\nb\"\"\" }"),
	] {
		let glob_list = ["*.md".to_owned()];
		let choice = file_choice(&glob_list, &[regex.to_owned()]);
		let text = value_text(&choice);
		assert_eq!(text, format!("[\"*.md\", {wanted}]"));
		let table: Table = format!("a = {text}\n").parse().unwrap();
		assert_eq!(table["a"], choice, "{text}");
	}
}
