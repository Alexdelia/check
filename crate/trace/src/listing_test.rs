use std::fs;
use std::os::unix::net::UnixListener;

use crate::Access;
use crate::test_support::Sandbox;

#[test]
fn listed_folder_is_its_names_and_kinds() {
	let sandbox = Sandbox::new();
	sandbox.write("a/one", "1");
	sandbox.folder("a/sub");
	let recorded = sandbox.record(&[("a", Access::List)]);
	sandbox.write("a/one", "2");
	sandbox.write("a/sub/deep", "");
	assert_eq!(sandbox.difference(&recorded), None);
	sandbox.write("a/two", "");
	assert_eq!(sandbox.difference(&recorded).as_deref(), Some("a"));
	sandbox.remove("a/two");
	assert_eq!(sandbox.difference(&recorded), None);
	sandbox.remove("a/one");
	sandbox.folder("a/one");
	assert_eq!(sandbox.difference(&recorded).as_deref(), Some("a"));
}

#[test]
fn ignored_entry_does_not_count() {
	let sandbox = Sandbox::new().ignore("a/target");
	sandbox.folder("a");
	let recorded = sandbox.record(&[("a", Access::List)]);
	sandbox.folder("a/target");
	assert_eq!(sandbox.difference(&recorded), None);
}

#[test]
fn entry_created_by_the_run_does_not_count() {
	let sandbox = Sandbox::new();
	sandbox.write("a/source", "1");
	sandbox.write("a/output", "1");
	let recorded = sandbox.record_with_output(&[("a", Access::List)], &["a/output", "a/temporary"]);
	sandbox.write("a/output", "2");
	assert_eq!(sandbox.difference(&recorded), None);
	sandbox.remove("a/output");
	assert_eq!(sandbox.difference(&recorded), None);
	sandbox.write("a/temporary", "");
	assert_eq!(sandbox.difference(&recorded).as_deref(), Some("a"));
}

#[test]
fn entry_that_was_an_input_before_it_was_written_counts() {
	let sandbox = Sandbox::new();
	sandbox.write("a/source", "1");
	let recorded = sandbox.record_with_output(
		&[("a", Access::List), ("a/source", Access::Stat)],
		&["a/source"],
	);
	sandbox.remove("a/source");
	assert_eq!(sandbox.difference(&recorded).as_deref(), Some("a"));
}

#[test]
fn own_and_ignored_entries_are_known_behind_a_link() {
	let sandbox = Sandbox::new().ignore("real/target");
	sandbox.write("real/output", "");
	sandbox.link("real", "link");
	let recorded = sandbox.record_with_output(&[("link", Access::List)], &["link/output"]);
	sandbox.remove("real/output");
	sandbox.folder("real/target");
	assert_eq!(sandbox.difference(&recorded), None);
	sandbox.write("real/new", "");
	assert_eq!(sandbox.difference(&recorded).as_deref(), Some("link"));
}

#[test]
fn entry_that_became_a_link_or_a_socket_counts() {
	let sandbox = Sandbox::new();
	sandbox.write("a/one", "");
	let recorded = sandbox.record(&[("a", Access::List)]);
	sandbox.link("two", "a/one");
	assert_eq!(sandbox.difference(&recorded).as_deref(), Some("a"));
	let linked = sandbox.record(&[("a", Access::List)]);
	sandbox.remove("a/one");
	let _socket = UnixListener::bind(sandbox.path("a/one")).unwrap();
	assert_eq!(sandbox.difference(&recorded).as_deref(), Some("a"));
	assert_eq!(sandbox.difference(&linked).as_deref(), Some("a"));
}

#[test]
fn folder_nobody_may_list_is_different_and_cannot_be_recorded() {
	let sandbox = Sandbox::new();
	sandbox.folder("a");
	let recorded = sandbox.record(&[("a", Access::List)]);
	sandbox.mode("a", 0o300);
	if fs::read_dir(sandbox.path("a")).is_ok() {
		return;
	}
	assert_eq!(sandbox.difference(&recorded).as_deref(), Some("a"));
	let error = sandbox.try_record(&[("a", Access::List)], &[]).unwrap_err();
	assert_eq!(error.to_string(), "a: cannot be read");
}
