use crate::Convention;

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
		fault("Feat: a").as_deref(),
		Some(
			"type `Feat` is not one of build, chore, ci, docs, feat, fix, perf, refactor, revert, style, test"
		)
	);
	let own = Convention {
		scope_list: vec!["api".to_owned(), "web/app".to_owned()],
		type_list: vec!["add".to_owned()],
	};
	assert_eq!(own.fault("add: a"), None);
	assert_eq!(own.fault("add(api): a"), None);
	assert_eq!(own.fault("add(web/app): a"), None);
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
