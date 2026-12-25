use std::env;
use std::fs;
use std::path::PathBuf;

use crate::Access;
use crate::never_input::is_in_store;
use crate::test_support::Sandbox;

fn store_file_list() -> Vec<PathBuf> {
	let path = env::var_os("PATH").unwrap_or_default();
	let mut list: Vec<PathBuf> = env::split_paths(&path)
		.flat_map(|folder| ["bash", "cat", "cargo", "sh"].map(|name| folder.join(name)))
		.filter_map(|program| fs::canonicalize(program).ok())
		.filter(|program| is_in_store(program))
		.collect();
	list.sort_unstable();
	list.dedup();
	list
}

#[test]
fn changed_link_and_changed_target_are_both_seen() {
	let sandbox = Sandbox::new();
	sandbox.write("one", "same");
	sandbox.write("two", "same");
	sandbox.link("one", "link");
	let recorded = sandbox.record(&[("link", Access::Read)]);
	assert_eq!(
		sandbox.stored_list(&recorded),
		[
			("link".to_owned(), Access::Read),
			("one".to_owned(), Access::Read)
		]
	);
	assert_eq!(sandbox.difference(&recorded), None);
	sandbox.link("two", "link");
	assert_eq!(sandbox.difference(&recorded).as_deref(), Some("link"));
	sandbox.link("one", "link");
	sandbox.write("one", "other");
	assert_eq!(sandbox.difference(&recorded).as_deref(), Some("link"));
}

#[test]
fn file_known_by_the_caller_is_read_through_a_link() {
	let mut sandbox = Sandbox::new();
	sandbox.write("one", "1");
	sandbox.link("one", "link");
	sandbox.track("link", "text of the link");
	let recorded = sandbox.record(&[("link", Access::Stat)]);
	sandbox.write("one", "2");
	assert_eq!(sandbox.difference(&recorded).as_deref(), Some("link"));
}

#[test]
fn link_to_nothing_is_an_input_until_it_leads_somewhere() {
	let sandbox = Sandbox::new();
	sandbox.link("nothing", "link");
	for access in [Access::Stat, Access::Absent] {
		let recorded = sandbox.record(&[("link", access)]);
		assert_eq!(sandbox.difference(&recorded), None);
		sandbox.write("nothing", "");
		assert_eq!(sandbox.difference(&recorded).as_deref(), Some("link"));
		sandbox.remove("nothing");
	}
	drop(
		sandbox
			.try_record(&[("link", Access::Read)], &[])
			.unwrap_err(),
	);
}

#[test]
fn path_through_a_linked_folder_is_recorded_under_its_real_name_too() {
	let sandbox = Sandbox::new();
	sandbox.write("real/deep/a", "1");
	sandbox.link("real", "link");
	let recorded = sandbox.record(&[
		("link/deep/a", Access::Stat),
		("link/deep/none/b", Access::Absent),
		("real/deep/../deep/a", Access::Stat),
	]);
	assert!(recorded.touches("real/deep/a".as_ref()));
	assert!(recorded.touches("real/deep/none/b".as_ref()));
	assert!(recorded.touches("link".as_ref()));
}

#[test]
fn file_that_ends_in_the_store_is_its_links_and_where_they_lead() {
	let list = store_file_list();
	let [first, second, ..] = list.as_slice() else {
		return;
	};
	let sandbox = Sandbox::new();
	sandbox.link(first.to_str().unwrap(), "tool");
	sandbox.link("tool", "again");
	for access in [Access::Read, Access::Stat] {
		let recorded = sandbox.record(&[("again", access)]);
		assert_eq!(
			sandbox.stored_list(&recorded),
			[
				("again".to_owned(), access),
				("tool".to_owned(), Access::Stat),
			]
		);
		let text = serde_json::to_string(&recorded).unwrap();
		assert!(text.contains(first.to_str().unwrap()), "{text}");
		sandbox.link(first.to_str().unwrap(), "again");
		assert_eq!(sandbox.difference(&recorded), None);
		sandbox.link(second.to_str().unwrap(), "again");
		assert_eq!(sandbox.difference(&recorded).as_deref(), Some("again"));
		sandbox.link("tool", "again");
	}
}

#[test]
fn interpreter_of_a_script_is_an_input() {
	let sandbox = Sandbox::new();
	let shell = sandbox.path("shell");
	sandbox.write("shell", "1");
	let nested = sandbox.path("nested");
	sandbox.write(
		"nested",
		&format!("#! {shell} -e\n", shell = shell.display()),
	);
	sandbox.write(
		"script",
		&format!("#!{nested}\n", nested = nested.display()),
	);
	sandbox.write("plain", &format!("#!{nested}\n", nested = nested.display()));
	sandbox.write("attribute", "#![feature(test)]\n");
	for name in ["nested", "script", "attribute"] {
		sandbox.mode(name, 0o755);
	}
	let name_list = |name| {
		let recorded = sandbox.record(&[(name, Access::Read)]);
		sandbox
			.stored_list(&recorded)
			.into_iter()
			.map(|entry| entry.0)
			.collect::<Vec<_>>()
	};
	assert_eq!(name_list("script"), ["nested", "script", "shell"]);
	assert_eq!(name_list("plain"), ["plain"]);
	assert_eq!(name_list("attribute"), ["attribute"]);
	let recorded = sandbox.record(&[("script", Access::Read)]);
	sandbox.write("shell", "2");
	assert_eq!(sandbox.difference(&recorded).as_deref(), Some("shell"));
}

#[test]
fn interpreter_that_was_only_looked_at_is_read_too() {
	let sandbox = Sandbox::new();
	sandbox.write("../a-shell", "1");
	let shell = sandbox.path("").parent().unwrap().join("a-shell");
	sandbox.write("script", &format!("#!{shell}\n", shell = shell.display()));
	sandbox.mode("script", 0o755);
	let recorded = sandbox.record(&[
		(shell.to_str().unwrap(), Access::Stat),
		("script", Access::Read),
	]);
	assert_eq!(sandbox.difference(&recorded), None);
	sandbox.write("../a-shell", "2");
	assert_eq!(sandbox.difference(&recorded).as_deref(), shell.to_str());
}

#[test]
fn step_up_that_stays_inside_the_root_is_stored_relative() {
	let sandbox = Sandbox::new();
	sandbox.write("one/a", "");
	sandbox.write("two/b", "");
	let recorded = sandbox.record(&[("one/../two/b", Access::Read)]);
	assert_eq!(
		sandbox.stored_list(&recorded),
		[
			("one/../two/b".to_owned(), Access::Read),
			("two/b".to_owned(), Access::Read),
		]
	);
}

#[test]
fn interpreter_that_is_missing_must_stay_missing() {
	let sandbox = Sandbox::new();
	let shell = sandbox.path("shell");
	sandbox.write("script", &format!("#!{shell}\n", shell = shell.display()));
	sandbox.mode("script", 0o755);
	let recorded = sandbox.record(&[("script", Access::Read)]);
	assert_eq!(
		sandbox.stored_list(&recorded),
		[
			("script".to_owned(), Access::Read),
			("shell".to_owned(), Access::Absent),
		]
	);
	sandbox.write("shell", "");
	assert_eq!(sandbox.difference(&recorded).as_deref(), Some("shell"));
}

#[test]
fn interpreter_found_from_an_unknown_folder_cannot_be_recorded() {
	let sandbox = Sandbox::new();
	sandbox.write("script", "#!bin/shell\n");
	sandbox.mode("script", 0o755);
	let error = sandbox
		.try_record(&[("script", Access::Read)], &[])
		.unwrap_err();
	assert!(
		error
			.to_string()
			.ends_with("/script: its interpreter is found from an unknown folder"),
		"{error}"
	);
}
