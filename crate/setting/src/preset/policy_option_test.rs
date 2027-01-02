use std::slice;

use ::policy::{CommitMessage, Convention, LineEnding, Policy};
use toml::Value;

use crate::Kind;
use crate::preset::test_support::Request;

const MESSAGE: &str = "commit-message";

fn built(name: &str, option_list: &[(&str, Value)]) -> Result<Kind, String> {
	let request = option_list
		.iter()
		.fold(Request::default(), |request, (option, value)| {
			request.option(option, value.clone())
		});
	request.build(name)
}

fn convention(convention: Option<Convention>) -> Kind {
	Kind::Policy(Policy::CommitMessage(CommitMessage {
		ascii: false,
		body: true,
		convention,
		limit: 100,
		pattern: None,
	}))
}

fn list(word_list: &[&str]) -> Value {
	Value::from(word_list.to_vec())
}

#[test]
fn a_convention_takes_its_types_and_scopes() {
	let chosen = ("convention", Value::from("conventional"));
	assert_eq!(
		built(MESSAGE, slice::from_ref(&chosen)),
		Ok(convention(Some(Convention::default())))
	);
	assert_eq!(
		built(
			MESSAGE,
			&[chosen, ("type", list(&["add"])), ("scope", list(&["api"]))]
		),
		Ok(convention(Some(Convention {
			scope_list: vec!["api".to_owned()],
			type_list: vec!["add".to_owned()],
		})))
	);
}

#[test]
fn a_type_or_a_scope_alone_says_what_is_missing() {
	for name in ["scope", "type"] {
		assert_eq!(
			built(MESSAGE, &[(name, list(&["a"]))]),
			Err(format!("key '{name}' needs convention = \"conventional\""))
		);
	}
}

#[test]
fn a_type_or_a_scope_no_message_can_have_is_refused() {
	for (key, word) in [
		("type", "feat!"),
		("type", "\u{2728}"),
		("type", "a b"),
		("scope", "a)b"),
		("scope", " "),
	] {
		let refused = built(
			MESSAGE,
			&[
				("convention", Value::from("conventional")),
				(key, list(&["fix", word])),
			],
		)
		.unwrap_err();
		let start = format!("key '{key}': no message can have the {key} `{word}`: ");
		assert!(refused.starts_with(&start), "{refused}");
	}
}

#[test]
fn options_of_the_file_policies_reach_them() {
	assert_eq!(
		built("line-ending", &[]),
		Ok(Kind::Policy(Policy::LineEnding { ending: None }))
	);
	for (name, ending) in [
		("crlf", LineEnding::CarriageReturnNewline),
		("lf", LineEnding::Newline),
	] {
		assert_eq!(
			built("line-ending", &[("ending", Value::from(name))]),
			Ok(Kind::Policy(Policy::LineEnding {
				ending: Some(ending)
			}))
		);
	}
	for shebang in [false, true] {
		assert_eq!(
			built("executable", &[("shebang", Value::from(shebang))]),
			Ok(Kind::Policy(Policy::Executable { shebang }))
		);
	}
	assert_eq!(
		built("executable", &[]),
		Ok(Kind::Policy(Policy::Executable { shebang: false }))
	);
}
