use crate::nix_expression::expression_length;

fn expression(text: &str) -> &str {
	text.split_at(expression_length(text.as_bytes(), b";")).0
}

#[test]
fn expression_ends_at_the_sign_outside_of_every_group() {
	for expected in [
		"a",
		"{ a = 1; }",
		"(x: { b = [ 1 ]; })",
		"\"a;b\"",
		"\"${f { a = \";\"; }};\"",
		"''a; ''${b;} ${c { d = 1; }} ''",
		"a # b; c\n",
		"a /* b; */ c",
	] {
		assert_eq!(expression(&format!("{expected}; rest")), expected);
	}
	assert_eq!(expression("a } b"), "a ");
	assert_eq!(expression("\"open; "), "\"open; ");
	assert_eq!(expression("''open; "), "''open; ");
}
