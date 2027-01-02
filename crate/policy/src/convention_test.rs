use crate::{Convention, convention_error};

fn fault(subject: &str) -> Option<String> {
	Convention::default().fault(subject)
}

#[test]
fn a_conventional_first_line_passes() {
	for subject in [
		"feat: a",
		"fix(ui): a",
		"feat!: a",
		"refactor(a-b, c/d)!: a: b",
		"chore(@scope/name): a",
		"docs(#12): a",
		"Feat: a",
		"FIX(ui): a",
	] {
		assert_eq!(fault(subject), None, "{subject}");
	}
}

#[test]
fn another_form_is_told() {
	for subject in [
		"a",
		"feat",
		"feat:a",
		"feat : a",
		"feat:  ",
		"feat(): a",
		"feat(a: b",
		"feat(a)b: c",
		"feat!!: a",
		": a",
		" feat: a",
		"feat (a): b",
	] {
		assert_eq!(
			fault(subject).as_deref(),
			Some("the first line is not `type(scope): text`"),
			"{subject}"
		);
	}
}

#[test]
fn an_unknown_type_or_scope_is_told_with_the_known_ones() {
	assert_eq!(
		fault("Feature: a").as_deref(),
		Some(
			"type `Feature` is not one of build, chore, ci, docs, feat, fix, perf, refactor, revert, style, test"
		)
	);
	let own = Convention {
		scope_list: vec!["api".to_owned(), "web/app".to_owned()],
		type_list: vec!["add".to_owned()],
	};
	assert_eq!(own.fault("add: a"), None);
	assert_eq!(own.fault("add(api): a"), None);
	assert_eq!(own.fault("Add(API, api): a"), None);
	assert_eq!(own.fault("add(Web/App): a"), None);
	assert_eq!(own.fault("add(api, api): a"), None);
	assert_eq!(
		own.fault("add(api,ui): a").as_deref(),
		Some("scope `ui` is not one of api, web/app")
	);
	assert_eq!(
		own.fault("feat: a").as_deref(),
		Some("type `feat` is not one of add")
	);
}

#[test]
fn a_word_that_can_stand_in_a_message_is_no_error() {
	let own = |scope: &str, kind: &str| Convention {
		scope_list: vec![scope.to_owned()],
		type_list: vec![kind.to_owned()],
	};
	assert_eq!(convention_error(&Convention::default()), None);
	assert_eq!(convention_error(&own("@web/app (a", "no-issue")), None);
	assert_eq!(
		own("@web/app (a", "x_\u{e9}").fault("x_\u{e9}(@web/app (a): b"),
		None
	);
	for (scope, kind) in [("a", "feat!"), ("a)", "feat"), ("", "feat"), ("a", "")] {
		let convention = own(scope, kind);
		assert!(convention_error(&convention).is_some(), "{scope} {kind}");
		assert!(convention.fault(&format!("{kind}({scope}): b")).is_some());
	}
}
