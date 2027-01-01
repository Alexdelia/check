use std::path::Path;

use crate::test_support::sample_load::only_check;

const EVERY_FILE: &str = "file = [\"**\"]";
const HARD: &str = "{ regex = '^(?!b)(a|aa|a.)+$(?<!a)' }";

#[test]
fn file_a_regex_gives_up_on_is_unsure_unless_a_pattern_gives_it_back() {
	let long = format!("{letter}!!", letter = "a".repeat(80));
	let path = Path::new(&long);
	for (top, line, is_unsure) in [
		("", format!("{EVERY_FILE}\nexclude = [{HARD}]"), true),
		(
			"",
			format!("{EVERY_FILE}\nexclude = [{HARD}, \"!aaa*\"]"),
			false,
		),
		("", format!("file = [{HARD}]"), true),
		(
			"",
			format!("{EVERY_FILE}\nexclude = [{{ regex = '^b' }}]"),
			false,
		),
		(
			&format!("exclude = [{HARD}]\n"),
			EVERY_FILE.to_owned(),
			true,
		),
	] {
		let text = format!("{top}[check.a]\nformat = [\"a\"]\ninput = []\n{line}\n");
		let rule = only_check(&text).file;
		assert!(rule.selects(path), "{text}");
		assert_eq!(rule.is_unsure(path), is_unsure, "{text}");
		assert!(!rule.is_unsure(Path::new("b")), "{text}");
	}
}
