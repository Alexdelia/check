use crate::Parser;
use crate::test_support::parse_stdout;

fn place(location: &str, run: &str) -> String {
	let text = format!(
		r#"{{"runs":[{{{run}"results":[{{"message":{{"text":"x"}},"locations":[{{"physicalLocation":{{"artifactLocation":{location}}}}}]}}]}}]}}"#
	);
	let parsed = parse_stdout(&Parser::Sarif, text.as_bytes());
	assert_eq!(parsed.finding_list.len(), 1);
	parsed.finding_list[0].place()
}

#[test]
fn base_may_have_a_base() {
	let location = r#"{"uri":"a.c","uriBaseId":"SRC"}"#;
	let base_list = |root: &str| {
		format!(
			r#""originalUriBaseIds":{{"ROOT":{root},"SRC":{{"uri":"src/","uriBaseId":"ROOT"}}}},"#
		)
	};
	assert_eq!(
		place(location, &base_list(r#"{"uri":"file:///repo/"}"#)),
		"/repo/src/a.c"
	);
	assert_eq!(
		place(
			location,
			&base_list(r#"{"description":{"text":"unknown"}}"#)
		),
		"src/a.c"
	);
}

#[test]
fn base_that_needs_itself_ends() {
	let run = r#""originalUriBaseIds":{"SRC":{"uri":"src/","uriBaseId":"SRC"}},"#;
	assert!(place(r#"{"uri":"a.c","uriBaseId":"SRC"}"#, run).ends_with("src/a.c"));
}

#[test]
fn index_names_a_listed_artifact() {
	let run = r#""artifacts":[{},{"location":{"uri":"src/a%20b.c"}}],"#;
	assert_eq!(place(r#"{"index":1}"#, run), "src/a b.c");
	assert_eq!(place(r#"{"index":1,"uri":"b.c"}"#, run), "b.c");
	for unknown in [r#"{"index":0}"#, r#"{"index":2}"#, r#"{"index":-1}"#] {
		assert_eq!(place(unknown, run), "");
	}
	assert_eq!(place(r#"{"index":1}"#, r#""artifacts":null,"#), "");
}

#[test]
fn single_slash_is_a_file_uri() {
	assert_eq!(place(r#"{"uri":"file:/repo/a.c"}"#, ""), "/repo/a.c");
}
