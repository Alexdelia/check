use crate::Code;

#[test]
fn name_of_a_variable_is_told() {
	let text = "env!(\"ONE\"); option_env!(\"TWO\"); env::var(\"THREE\"); env::var_os(\"FOUR\")";
	let code = Code::of(text);
	let found = code.variable_read();
	assert_eq!(found.name_list, ["ONE", "TWO", "THREE", "FOUR"]);
	assert!(!found.has_unknown);
}

#[test]
fn name_that_is_not_there_is_unknown() {
	for text in ["env::var(name)", "env::vars()", "map(env::var)"] {
		assert!(Code::of(text).variable_read().has_unknown, "{text}");
	}
	assert!(!Code::of("let environment = 1;").variable_read().has_unknown);
}
