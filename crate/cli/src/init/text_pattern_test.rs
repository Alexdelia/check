use crate::test_support::translated_hook::translated;

const FILE_LIST: &[(&str, &str)] = &[("a.txt", "x\n")];

#[test]
fn argument_and_bytes_of_a_pattern_are_kept() {
	for (entry, argument, wanted) in [
		("abc", "[]", "abc"),
		("abc", "[-i]", "(?i)abc"),
		("abc", "[--ignore-case]", "(?i)abc"),
		(
			r"\xc2\xa0|\xe2\x80[\x8b-\x8f]",
			"[]",
			r"(?-u)\xc2\xa0|\xe2\x80[\x8b-\x8f]",
		),
		(r"\xA0", "[-i]", r"(?i-u)\xA0"),
		(r"[^\x00-\x7F]\\x80", "[]", r"[^\x00-\x7F]\\x80"),
	] {
		let found = translated(
			&format!(
				"  - id: ban\n    language: pygrep\n    entry: '{entry}'\n    args: {argument}\n"
			),
			FILE_LIST,
			&[],
		);
		let shown = toml::Value::from(wanted).to_string();
		assert!(
			found.text.contains(&format!("\npattern = {shown}\n")),
			"{shown}: {found:?}"
		);
	}
}

#[test]
fn pattern_the_preset_cannot_judge_is_left_out() {
	for (line, cause) in [
		(
			"entry: a\n    args: [--negate]",
			"its argument --negate has no place",
		),
		(
			"entry: a\n    args: [-i, --negate]",
			"its argument --negate has no place",
		),
		(
			"entry: a.b\n    args: [--multiline]",
			"matches over several lines",
		),
		("entry: a(?!b)", "check refuses it"),
		("files: a", "holds no pattern"),
	] {
		let found = translated(
			&format!("  - id: ban\n    language: pygrep\n    {line}\n"),
			FILE_LIST,
			&[],
		);
		assert!(!found.text.contains("[check.ban]"), "{line}: {found:?}");
		assert!(
			found.left_out_list.iter().any(|text| text.contains(cause)),
			"{cause}: {found:?}"
		);
	}
}
