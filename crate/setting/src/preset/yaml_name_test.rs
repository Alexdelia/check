use crate::preset::yaml_name::named_list;

const KEY: &str = "ignore-from-file";

fn owned(list: &[&str]) -> Vec<String> {
	list.iter().map(|&text| text.to_owned()).collect()
}

#[test]
fn name_is_read_in_each_usual_form() {
	for (text, expected) in [
		("ignore-from-file: .lintignore\n", &[".lintignore"][..]),
		(
			"ignore-from-file: '.lint ignore' # why\n",
			&[".lint ignore"],
		),
		("ignore-from-file: [a, \"b\"]\nrules: {}\n", &["a", "b"]),
		("ignore-from-file: [\n  a,\n  b,\n]\n", &["a", "b"]),
		(
			"ignore-from-file:\n  # both\n  - a\n\n  - 'b'\nrules: {}\n",
			&["a", "b"],
		),
		(
			"rules:\n  colons:\n    ignore-from-file: a\nignore-from-file: b\n",
			&["a", "b"],
		),
		("{\"ignore-from-file\": a, rules: {}}", &["a"]),
		("# ignore-from-file: a\n", &[]),
		("extends: default\n", &[]),
	] {
		assert_eq!(named_list(text, KEY), Some(owned(expected)), "{text}");
	}
}

#[test]
fn name_in_a_strange_form_is_no_guess() {
	for text in [
		"ignore-from-file: >-\n  a\n",
		"ignore-from-file: |\n  a\n",
		"ignore-from-file: *place\n",
		"ignore-from-file: &place a\n",
		"ignore-from-file: \"a\\x2fb\"\n",
		"ignore-from-file:\n  a\n",
		"ignore-from-file: [a\n",
		"ignore-from-file: [*place]\n",
		"? ignore-from-file\n: a\n",
		"ignore-from-file: 'a #b'\n",
	] {
		assert_eq!(named_list(text, KEY), None, "{text}");
	}
}
