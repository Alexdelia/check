use crate::HookEvent;

#[test]
fn every_event_has_its_git_name() {
	assert_eq!(
		HookEvent::list().map(HookEvent::name),
		["commit-msg", "pre-commit", "pre-merge-commit", "pre-push"]
	);
}

#[test]
fn name_is_read_back_and_serialized() {
	for event in HookEvent::list() {
		assert_eq!(HookEvent::from_name(event.name()), Some(event));
		assert_eq!(
			serde_json::to_string(&event).unwrap(),
			format!("\"{name}\"", name = event.name())
		);
	}
}

#[test]
fn unknown_name_is_refused() {
	for name in ["", "post-commit", "PreCommit", "pre-commit "] {
		assert_eq!(HookEvent::from_name(name), None);
	}
}
