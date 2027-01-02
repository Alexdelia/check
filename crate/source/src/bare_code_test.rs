use crate::hidden_list;

fn hidden_text(text: &str) -> Vec<&str> {
	hidden_list(text)
		.into_iter()
		.map(|range| text.get(range).unwrap())
		.collect()
}

#[test]
fn text_and_comments_are_hidden_code_is_not() {
	assert_eq!(
		hidden_text(
			"let a = \"b\\\"c\"; // d\n/* e /* f */ */ let g = r#\"h\"i\"#;\n/// j\nk('l', b\"m\")"
		),
		[
			"\"b\\\"c\"",
			"// d",
			"/* e /* f */ */",
			"r#\"h\"i\"#",
			"/// j",
			"'l'",
			"b\"m\""
		]
	);
}

#[test]
fn a_shell_line_is_hidden_an_inner_attribute_is_not() {
	assert_eq!(hidden_text("#!/bin/env run\nfn a() {}"), ["#!/bin/env run"]);
	assert_eq!(hidden_text("#![a(b)]\n"), Vec::<&str>::new());
	assert_eq!(hidden_text("\u{feff}a"), ["\u{feff}"]);
}

#[test]
fn a_raw_name_and_a_label_keep_what_follows() {
	assert_eq!(hidden_text("r#type"), Vec::<&str>::new());
	assert_eq!(hidden_text("'a: loop {}"), ["'"]);
}

#[test]
fn text_without_an_end_hides_the_rest() {
	assert_eq!(hidden_text("a \"b\n#[c]"), ["\"b\n#[c]"]);
	assert_eq!(hidden_text("a /* b\n#[c]"), ["/* b\n#[c]"]);
	assert_eq!(hidden_text(""), Vec::<&str>::new());
}
