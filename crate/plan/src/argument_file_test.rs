use crate::argument_file::with_argument_file;

fn read(name: &str) -> Option<String> {
	let text = match name {
		"a" => "-q\n@b\n",
		"b" => "@a\n@gone\n--lf\n",
		_ => return None,
	};
	Some(text.to_owned())
}

#[test]
fn file_named_in_a_file_is_read_and_each_one_once() {
	assert_eq!(
		with_argument_file("-x @a", &read),
		["-x @a", "-q\n@b\n", "@a\n@gone\n--lf\n"]
	);
	for text in ["@", "a@b", "@gone", "-q"] {
		assert_eq!(with_argument_file(text, &read), [text]);
	}
}
