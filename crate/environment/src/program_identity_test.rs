use std::fs::{self, File, Permissions};
use std::os::unix::fs::PermissionsExt as _;
use std::time::{Duration, SystemTime};

use crate::test_support::{Sandbox, preset_command};

const FIRST: &str = "nix/store/aaa-tool-1/bin/tool";
const WRAPPED: &str = "nix/store/bbb-profile/bin/tool";

fn part(sandbox: &Sandbox) -> String {
	sandbox.part(&preset_command(&["tool"]), "program tool")
}

#[test]
fn program_replaced_with_the_same_size_and_time_is_hashed_again() {
	let sandbox = Sandbox::new();
	let long_ago = SystemTime::UNIX_EPOCH + Duration::from_secs(1_000_000);
	let place = |text: &str| {
		let path = sandbox.program("bin/tool", text);
		File::options()
			.write(true)
			.open(path)
			.unwrap()
			.set_modified(long_ago)
			.unwrap();
	};
	place("one");
	let one = part(&sandbox);
	assert_eq!(part(&sandbox), one);
	place("two");
	let two = part(&sandbox);
	assert_ne!(two, one);
	place("one");
	assert_eq!(part(&sandbox), one);
}

#[test]
fn program_of_the_store_is_its_roots() {
	let sandbox = Sandbox::new();
	let tool = sandbox.program(FIRST, "tool");
	let direct = sandbox.link("bin/tool", &tool);
	assert_eq!(part(&sandbox), "aaa-tool-1");
	fs::remove_file(direct).unwrap();
	let wrapped = sandbox.link(WRAPPED, &tool);
	drop(sandbox.link("profile", wrapped.parent().unwrap()));
	drop(sandbox.link("chain", "profile/tool"));
	drop(sandbox.link("bin/tool", "../chain"));
	assert_eq!(part(&sandbox), "bbb-profile aaa-tool-1");
}

#[test]
fn link_that_leaves_the_store_is_known_by_content() {
	let sandbox = Sandbox::new();
	let outside = sandbox.program("opt/tool", "one");
	let inside = sandbox.link(FIRST, outside);
	drop(sandbox.link("bin/tool", inside));
	let one = part(&sandbox);
	drop(sandbox.program("opt/tool", "two"));
	assert_ne!(part(&sandbox), one);
}

#[test]
fn program_behind_a_chain_of_links_is_followed() {
	let sandbox = Sandbox::new();
	drop(sandbox.program("opt/1/tool", "one"));
	drop(sandbox.program("opt/2/tool", "two"));
	let current = sandbox.link("opt/current", "1");
	drop(sandbox.link("bin/tool", "../opt/current/tool"));
	let one = part(&sandbox);
	fs::remove_file(current).unwrap();
	drop(sandbox.link("opt/current", "2"));
	assert_ne!(part(&sandbox), one);
}

#[test]
fn program_named_by_a_wrapper_script_is_followed() {
	for text in [
		"#!/bin/sh\nexec '{opt}/real' \"$@\"\n",
		"#!/bin/sh\nexec \"$(dirname \"$0\")/../opt/real\" \"$@\"\n",
		"#!/bin/sh\nhere=${0%/*}\nexec $here/../opt/real \"$@\"\n",
		"#!/bin/sh\ncd \"${0%/*}\" && exec ../opt/real\n",
		"#!{opt}/real\n",
		"#!/usr/bin/env real\n",
		"#!/usr/bin/env -S real --quiet\n",
	] {
		let mut sandbox = Sandbox::new();
		sandbox.search_in(&["bin", "opt"]);
		let folder = sandbox.path("opt");
		drop(sandbox.program("opt/real", "one"));
		drop(sandbox.program("bin/tool", &text.replace("{opt}", folder.to_str().unwrap())));
		let one = part(&sandbox);
		assert_eq!(part(&sandbox), one, "{text}");
		drop(sandbox.program("opt/real", "two"));
		assert_ne!(part(&sandbox), one, "{text}");
	}
}

#[test]
fn scripts_that_name_each_other_end() {
	let sandbox = Sandbox::new();
	let other = sandbox.path("bin/other");
	drop(sandbox.program(
		"bin/tool",
		&format!("#!/bin/sh\nexec {other}\n", other = other.display()),
	));
	drop(sandbox.program("bin/other", "#!/bin/sh\nexec ./tool\n"));
	let one = part(&sandbox);
	drop(sandbox.program("bin/other", "#!/bin/sh\nexec ./tool again\n"));
	assert_ne!(part(&sandbox), one);
}

#[test]
fn program_that_cannot_be_read_is_known_by_its_metadata() {
	let sandbox = Sandbox::new();
	let place = |text: &str| {
		let path = sandbox.path("bin/tool");
		if path.exists() {
			fs::remove_file(&path).unwrap();
		}
		fs::set_permissions(
			sandbox.program("bin/tool", text),
			Permissions::from_mode(0o111),
		)
		.unwrap();
	};
	place("one");
	let one = part(&sandbox);
	assert_eq!(part(&sandbox), one);
	place("other");
	assert_ne!(part(&sandbox), one);
}

#[test]
fn file_changed_a_moment_ago_is_not_remembered() {
	let mut sandbox = Sandbox::new();
	drop(sandbox.program("bin/tool", "one"));
	sandbox.now = jiff::Timestamp::UNIX_EPOCH;
	let one = part(&sandbox);
	let key_count = |place: &Sandbox| place.store().size().unwrap().file_count;
	let before = key_count(&sandbox);
	sandbox.now = jiff::Timestamp::from_second(1).unwrap();
	assert_eq!(part(&sandbox), one);
	assert_eq!(key_count(&sandbox), before.saturating_add(1));
}
