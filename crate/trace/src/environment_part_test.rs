use std::path::PathBuf;

use crate::test_support::Sandbox;
use crate::{Access, EnvironmentPart, RecordedInput, Role};

const NOTHING: [PathBuf; 0] = [];

fn environment() -> Sandbox {
	let mut sandbox = Sandbox::new();
	for name in ["a", ".venv/requests", "../home"] {
		sandbox.write(name, "1");
	}
	sandbox.set_role(
		".venv/requests",
		Role::Environment(PathBuf::from(".venv/requests")),
	);
	sandbox
}

fn used(sandbox: &Sandbox) -> RecordedInput {
	sandbox.record(&[
		("a", Access::Read),
		(".venv/requests", Access::Read),
		(&sandbox.outside("home"), Access::Stat),
	])
}

fn changed(sandbox: &Sandbox, part: &EnvironmentPart) -> Vec<PathBuf> {
	sandbox
		.with_place(|place| part.changed_list(place))
		.unwrap()
}

#[test]
fn record_is_split_into_the_tree_and_the_rest() {
	let sandbox = environment();
	let (tree, part) = used(&sandbox).split();
	assert_eq!(sandbox.stored_list(&tree), [("a".to_owned(), Access::Read)]);
	assert!(!part.is_empty());
	assert_eq!(changed(&sandbox, &part), NOTHING);

	sandbox.write("a", "2");
	assert_eq!(sandbox.difference(&tree).as_deref(), Some("a"));
	assert_eq!(changed(&sandbox, &part), NOTHING);
	sandbox.write("a", "1");
	sandbox.write(".venv/requests", "2");
	sandbox.write("../home", "2");
	assert_eq!(sandbox.difference(&tree), None);
	assert_eq!(
		changed(&sandbox, &part),
		[
			PathBuf::from(sandbox.outside("home")),
			PathBuf::from(".venv/requests"),
		]
	);
}

#[test]
fn unreadable_file_has_the_key_of_its_look() {
	let sandbox = environment();
	let key = || used(&sandbox).split().1.key();
	let hide = |text: &str| {
		sandbox.write("../home", text);
		sandbox.mode("../home", 0);
	};
	let look = |text: &str| {
		sandbox.mode("../home", 0o600);
		hide(text);
		key()
	};
	assert_ne!(look("1"), look("22"));
	let known = key();
	assert_eq!(key(), known);
}

#[test]
fn part_has_the_key_of_what_it_holds() {
	let sandbox = environment();
	let part = |used_now: &Sandbox| used(used_now).split().1;
	let first = part(&sandbox);
	let text = serde_json::to_string(&first).unwrap();
	let again: EnvironmentPart = serde_json::from_str(&text).unwrap();
	assert_eq!(again.key(), first.key());
	sandbox.write("a", "2");
	assert_eq!(part(&sandbox).key(), first.key());
	sandbox.write("../home", "2");
	assert_ne!(part(&sandbox).key(), first.key());
	sandbox.write("../home", "1");
	assert_eq!(part(&sandbox).key(), first.key());
	sandbox.mode(".venv/requests", 0o755);
	assert_ne!(part(&sandbox).key(), first.key());
}

#[test]
fn name_that_only_becomes_known_leaves_the_key() {
	let mut sandbox = Sandbox::new();
	sandbox.write("../home/a", "");
	let part = |used_now: &Sandbox| {
		let folder = used_now.outside("home");
		used_now.record(&[(&folder, Access::List)]).split().1
	};
	let before = part(&sandbox);
	sandbox.set_role(
		"../home/a",
		Role::Tree {
			id: None,
			path: PathBuf::from("a"),
		},
	);
	assert_ne!(part(&sandbox), before);
	assert_eq!(part(&sandbox).key(), before.key());
	sandbox.write("../home/b", "");
	assert_ne!(part(&sandbox).key(), before.key());
}

#[test]
fn record_without_an_environment_has_an_empty_part() {
	let sandbox = environment();
	let (_, part) = sandbox.record(&[("a", Access::Read)]).split();
	assert!(part.is_empty());
}
