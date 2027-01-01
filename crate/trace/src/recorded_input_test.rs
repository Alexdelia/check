use std::fs;
use std::io::ErrorKind;
use std::os::unix::net::UnixListener;

use crate::Access;
use crate::test_support::Sandbox;

fn changed_after(sandbox: &Sandbox, name: &str, access: Access, change: impl FnOnce()) -> bool {
	let recorded = sandbox.record(&[(name, access)]);
	assert_eq!(sandbox.difference(&recorded), None);
	change();
	let difference = sandbox.difference(&recorded);
	assert!(difference.is_none() || difference.as_deref() == Some(name));
	difference.is_some()
}

#[test]
fn read_file_is_its_content_and_its_execute_bit() {
	let sandbox = Sandbox::new();
	sandbox.write("a", "1");
	assert!(!changed_after(&sandbox, "a", Access::Read, || {
		sandbox.write("a", "1");
	}));
	assert!(changed_after(&sandbox, "a", Access::Read, || {
		sandbox.write("a", "2");
	}));
	assert!(changed_after(&sandbox, "a", Access::Read, || {
		sandbox.mode("a", 0o755);
	}));
	assert!(changed_after(&sandbox, "a", Access::Read, || {
		sandbox.remove("a");
	}));
}

#[test]
fn file_only_looked_at_inside_the_root_is_its_content_too() {
	let sandbox = Sandbox::new();
	sandbox.write("a", "1");
	assert!(changed_after(&sandbox, "a", Access::Stat, || {
		sandbox.write("a", "2");
	}));
}

#[test]
fn file_only_looked_at_outside_the_root_is_its_content_and_its_execute_bit() {
	let sandbox = Sandbox::new();
	sandbox.write("../out", "1");
	let recorded = sandbox.record(&[("../out", Access::Stat)]);
	assert_eq!(
		sandbox.stored_list(&recorded),
		[
			("TOP/out".to_owned(), Access::Stat),
			("TOP/root/../out".to_owned(), Access::Stat),
		]
	);

	let outside = sandbox.path("").parent().unwrap().join("out");
	let name = outside.to_str().unwrap();
	assert!(changed_after(&sandbox, name, Access::Stat, || {
		sandbox.write("../out", "longer");
	}));
	assert!(!changed_after(&sandbox, name, Access::Stat, || {
		sandbox.age("../out", 7);
	}));
	assert!(changed_after(&sandbox, name, Access::Stat, || {
		sandbox.mode("../out", 0o755);
	}));
	assert!(!changed_after(&sandbox, name, Access::Stat, || {}));
	assert!(changed_after(&sandbox, name, Access::Read, || {
		sandbox.write("../out", "3");
	}));
}

#[test]
fn folder_only_looked_at_is_its_existence() {
	let sandbox = Sandbox::new();
	sandbox.folder("a");
	assert!(!changed_after(&sandbox, "a", Access::Stat, || {
		sandbox.write("a/new", "");
	}));
	assert!(!changed_after(&sandbox, "a", Access::Read, || {}));
	assert!(changed_after(&sandbox, "a", Access::Stat, || {
		fs::remove_dir_all(sandbox.path("a")).unwrap();
		sandbox.write("a", "");
	}));
}

#[test]
fn absent_file_holds_until_it_is_there() {
	let sandbox = Sandbox::new();
	sandbox.write("file", "");
	assert!(!changed_after(&sandbox, "deep/a", Access::Absent, || {}));
	assert!(!changed_after(&sandbox, "file/a", Access::Absent, || {}));
	assert!(changed_after(&sandbox, "deep/a", Access::Absent, || {
		sandbox.write("deep/a", "");
	}));
}

#[test]
fn file_absent_for_the_program_and_there_now_never_holds() {
	let sandbox = Sandbox::new();
	sandbox.write("a", "");
	let recorded = sandbox.record(&[("a", Access::Absent)]);
	assert_eq!(sandbox.difference(&recorded).as_deref(), Some("a"));
}

#[test]
fn input_gone_since_the_run_cannot_be_recorded() {
	let sandbox = Sandbox::new();
	sandbox.write("file", "");
	for (name, access) in [
		("a", Access::Read),
		("a", Access::Stat),
		("a", Access::List),
		("file", Access::List),
	] {
		let error = sandbox.try_record(&[(name, access)], &[]).unwrap_err();
		assert_eq!(error.kind(), ErrorKind::NotFound);
		assert_eq!(
			error.to_string(),
			format!("{name}: changed since the program used it")
		);
	}
}

#[test]
fn file_nobody_may_read_is_refused_and_cannot_be_a_read_input() {
	let sandbox = Sandbox::new();
	sandbox.write("a", "1");
	sandbox.mode("a", 0o000);
	if fs::read(sandbox.path("a")).is_ok() {
		return;
	}
	assert!(changed_after(&sandbox, "a", Access::Stat, || {
		sandbox.mode("a", 0o644);
	}));
	sandbox.mode("a", 0o000);
	let error = sandbox.try_record(&[("a", Access::Read)], &[]).unwrap_err();
	assert_eq!(error.kind(), ErrorKind::PermissionDenied);
	assert_eq!(error.to_string(), "a: cannot be read");
}

#[test]
fn special_file_is_never_opened() {
	let sandbox = Sandbox::new();
	let _socket = UnixListener::bind(sandbox.path("a")).unwrap();
	assert!(changed_after(&sandbox, "a", Access::Read, || {
		sandbox.remove("a");
		sandbox.write("a", "");
	}));
}

#[test]
fn known_content_is_not_read_again() {
	let mut sandbox = Sandbox::new();
	sandbox.write("a", "1");
	sandbox.track("a", "id 1");
	let recorded = sandbox.record(&[("a", Access::Stat)]);
	sandbox.write("a", "2");
	assert_eq!(sandbox.difference(&recorded), None);
	sandbox.track("a", "id 2");
	assert_eq!(sandbox.difference(&recorded).as_deref(), Some("a"));
}

#[test]
fn known_content_does_not_hide_a_file_that_is_gone_or_replaced() {
	let mut sandbox = Sandbox::new();
	sandbox.write("a", "1");
	sandbox.write("b", "1");
	sandbox.track("a", "id 1");
	let recorded = sandbox.record(&[("a", Access::Read)]);
	sandbox.remove("a");
	assert_eq!(sandbox.difference(&recorded).as_deref(), Some("a"));
	sandbox.link("b", "a");
	assert_eq!(sandbox.difference(&recorded).as_deref(), Some("a"));
}

#[test]
fn ignored_and_immutable_files_are_no_input() {
	let sandbox = Sandbox::new().ignore("target").ignore("gone");
	sandbox.write("a", "1");
	sandbox.folder("target");
	let recorded = sandbox.record(&[
		("/nix/store/hash-a/b", Access::Read),
		("/proc/self", Access::Stat),
		("a", Access::Read),
		("gone", Access::Read),
		("target", Access::List),
	]);
	assert_eq!(
		sandbox.stored_list(&recorded),
		[("a".to_owned(), Access::Read)]
	);
}

#[test]
fn first_difference_follows_the_order_of_the_paths() {
	let sandbox = Sandbox::new();
	for name in ["a", "b", "c"] {
		sandbox.write(name, "1");
	}
	let recorded = sandbox.record(&[
		("c", Access::Read),
		("a", Access::Read),
		("b", Access::Read),
	]);
	sandbox.write("c", "2");
	sandbox.write("b", "2");
	assert_eq!(sandbox.difference(&recorded).as_deref(), Some("b"));
}

#[test]
fn program_nobody_may_read_is_named_even_when_its_content_is_known() {
	let mut sandbox = Sandbox::new();
	sandbox.write("a", "1");
	sandbox.track("a", "id 1");
	sandbox.mode("a", 0o111);
	if fs::read(sandbox.path("a")).is_ok() {
		return;
	}
	let error = sandbox.try_record(&[("a", Access::Read)], &[]).unwrap_err();
	assert_eq!(error.kind(), ErrorKind::PermissionDenied);
	assert!(
		error
			.to_string()
			.starts_with(sandbox.path("a").to_str().unwrap()),
		"{error}"
	);
}

#[test]
fn record_without_an_input_is_touched_by_nothing() {
	let sandbox = Sandbox::new();
	let recorded = sandbox.record(&[]);
	assert_eq!(sandbox.difference(&recorded), None);
	assert!(!recorded.touches("a/b".as_ref()));
}
