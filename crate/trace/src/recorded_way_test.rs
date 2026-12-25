use std::fs;
use std::io::ErrorKind;
use std::path::Path;

use crate::Access;
use crate::test_support::Sandbox;

#[test]
fn file_reached_from_an_ignored_folder_is_an_input() {
	let sandbox = Sandbox::new().ignore("target");
	sandbox.folder("target");
	sandbox.write("license", "1");
	let recorded = sandbox.record(&[
		("target/../license", Access::Stat),
		("target/../forbidden", Access::Absent),
	]);
	assert_eq!(
		sandbox.stored_list(&recorded),
		[
			("forbidden".to_owned(), Access::Absent),
			("license".to_owned(), Access::Stat),
		]
	);
	sandbox.write("forbidden", "");
	assert_eq!(sandbox.difference(&recorded).as_deref(), Some("forbidden"));
	sandbox.remove("forbidden");
	sandbox.write("license", "2");
	assert_eq!(sandbox.difference(&recorded).as_deref(), Some("license"));
}

#[test]
fn file_reached_through_a_link_in_an_ignored_folder_is_an_input() {
	let sandbox = Sandbox::new().ignore("target");
	sandbox.folder("target");
	sandbox.write("source/a", "1");
	sandbox.link("../source", "target/current");
	sandbox.link("../source/a", "target/a");
	for name in ["target/current/a", "target/a"] {
		let recorded = sandbox.record(&[(name, Access::Stat)]);
		assert_eq!(
			sandbox.stored_list(&recorded),
			[("source/a".to_owned(), Access::Stat)]
		);
	}
}

#[test]
fn ignored_file_reached_from_elsewhere_stays_ignored() {
	let sandbox = Sandbox::new().ignore("target");
	sandbox.write("target/a", "1");
	sandbox.folder("source");
	let recorded = sandbox.record(&[("source/../target/a", Access::Read)]);
	assert_eq!(sandbox.stored_list(&recorded), []);
}

#[test]
fn every_link_of_a_chain_touches() {
	let sandbox = Sandbox::new();
	sandbox.write("one/x", "1");
	sandbox.link("one", "middle");
	sandbox.link("middle", "first");
	sandbox.link("first/x", "file");
	let recorded = sandbox.record(&[("first/x", Access::Read), ("file", Access::Stat)]);
	for name in ["file", "first", "middle", "one/x"] {
		assert!(recorded.touches(Path::new(name)), "{name}");
	}
	assert_eq!(sandbox.difference(&recorded), None);
	sandbox.write("two/x", "1");
	sandbox.link("two", "middle");
	assert!(sandbox.difference(&recorded).is_some());
}

#[test]
fn missing_end_of_a_link_touches() {
	let sandbox = Sandbox::new();
	sandbox.folder("made");
	sandbox.link("made/conf", "conf");
	for access in [Access::Absent, Access::Stat] {
		let recorded = sandbox.record(&[("conf", access)]);
		assert!(recorded.touches(Path::new("made/conf")));
		assert!(recorded.touches(Path::new("conf")));
		assert_eq!(sandbox.difference(&recorded), None);
	}
}

#[test]
fn links_in_a_circle_are_inputs() {
	let sandbox = Sandbox::new();
	sandbox.link("b", "a");
	sandbox.link("a", "b");
	let recorded = sandbox.record(&[("a", Access::Stat), ("a/x", Access::Stat)]);
	assert_eq!(sandbox.difference(&recorded), None);
	sandbox.link("c", "b");
	assert!(sandbox.difference(&recorded).is_some());
}

#[test]
fn step_up_from_a_missing_folder_is_not_guessed() {
	let sandbox = Sandbox::new();
	sandbox.write("a", "1");
	let recorded = sandbox.record(&[("none/../a", Access::Absent)]);
	assert_eq!(
		sandbox.stored_list(&recorded),
		[("none/../a".to_owned(), Access::Absent)]
	);
	assert_eq!(sandbox.difference(&recorded), None);
	sandbox.folder("none");
	assert_eq!(sandbox.difference(&recorded).as_deref(), Some("none/../a"));
}

#[test]
fn step_up_from_a_folder_that_is_gone_is_the_file_it_led_to() {
	let sandbox = Sandbox::new();
	sandbox.write("a", "1");
	let recorded = sandbox.record(&[("gone/../a", Access::Read)]);
	assert_eq!(
		sandbox.stored_list(&recorded),
		[("a".to_owned(), Access::Read)]
	);
}

#[test]
fn file_changed_under_another_name_cannot_be_recorded() {
	let sandbox = Sandbox::new().ignore("target");
	sandbox.write("real/a", "1");
	sandbox.write("target/a", "1");
	sandbox.link("real", "link");
	sandbox.link("target/a", "cache");
	let error = sandbox
		.try_record(&[("link/a", Access::Stat)], &["real/a"])
		.unwrap_err();
	assert_eq!(error.kind(), ErrorKind::InvalidData);
	assert_eq!(
		error.to_string(),
		format!(
			"{path}: changed by the run under another name",
			path = sandbox.path("link/a").display()
		)
	);
	drop(sandbox.record_with_output(&[("real/a", Access::Stat)], &["real/a"]));
	drop(sandbox.record_with_output(&[("cache", Access::Stat)], &["target/a"]));
}

#[test]
fn what_nobody_may_open_is_seen_when_it_opens() {
	let sandbox = Sandbox::new();
	sandbox.write("../key", "secret");
	sandbox.folder("../private");
	sandbox.mode("../key", 0o000);
	sandbox.mode("../private", 0o000);
	if fs::read(sandbox.path("../key")).is_ok() {
		return;
	}
	for (name, mode) in [("../key", 0o600), ("../private", 0o700)] {
		let recorded = sandbox.record(&[(name, Access::Stat)]);
		assert_eq!(sandbox.difference(&recorded), None);
		sandbox.mode(name, mode);
		assert!(sandbox.difference(&recorded).is_some(), "{name}");
	}
}

#[test]
fn exclude_file_of_an_ignored_repository_is_an_input() {
	let sandbox = Sandbox::new().ignore(".git");
	sandbox.write(".git/info/exclude", "a");
	sandbox.write(".git/config", "a");
	let recorded = sandbox.record(&[
		(".git/config", Access::Read),
		(".git/info/exclude", Access::Read),
	]);
	assert_eq!(
		sandbox.stored_list(&recorded),
		[(".git/info/exclude".to_owned(), Access::Read)]
	);
}
