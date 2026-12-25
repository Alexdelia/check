use std::path::PathBuf;

use crate::panic_text::{PanicText, Place};

fn place(path: &str, line: u32, column: Option<u32>) -> Place {
	Place {
		column,
		line,
		path: PathBuf::from(path),
	}
}

fn text(detail_list: &[&str], message: Option<&str>, place_list: Vec<Place>) -> PanicText {
	PanicText {
		detail_list: detail_list.iter().map(|line| (*line).to_owned()).collect(),
		message: message.map(str::to_owned),
		place_list,
	}
}

#[test]
fn assertion_gives_place_message_and_values() {
	let output = "out line\n\nthread 't::bad' (10) panicked at crate/one/src/lib.rs:7:69:\nassertion `left == right` failed: sign of 3\n  left: 1\n right: 2\nnote: run with `RUST_BACKTRACE=1` environment variable to display a backtrace\nlater\n";
	assert_eq!(
		PanicText::read(output, "t::bad"),
		text(
			&["  left: 1", " right: 2"],
			Some("assertion `left == right` failed: sign of 3"),
			vec![place("crate/one/src/lib.rs", 7, Some(69)); 2]
		)
	);
}

#[test]
fn last_panic_of_the_test_thread_wins_and_the_other_places_follow() {
	let output = "thread '<unnamed>' (1) panicked at src/lib.rs:1:2:\ninner\nnote: run with `RUST_BACKTRACE=1`\nthread 'joined' (2) panicked at src/lib.rs:3:4:\ncaught\nstack backtrace:\n  0: x\nthread 'joined' (2) panicked at /rustc/x/y.rs:5:6:\nouter\n\nmore\nthread '<unnamed>' (3) panicked at src/z.rs:7:8:\nlast\n";
	assert_eq!(
		PanicText::read(output, "joined"),
		text(
			&["more"],
			Some("outer"),
			vec![
				place("/rustc/x/y.rs", 5, Some(6)),
				place("src/lib.rs", 1, Some(2)),
				place("src/lib.rs", 3, Some(4)),
				place("/rustc/x/y.rs", 5, Some(6)),
				place("src/z.rs", 7, Some(8)),
			]
		)
	);
	assert_eq!(
		PanicText::read(output, "other").message.as_deref(),
		Some("last")
	);
}

#[test]
fn snapshot_gives_its_source_and_the_changed_lines() {
	let output = "Snapshot file: src/snapshots/a.snap\nSource: src/lib.rs:3\n\u{2500}\n-old snapshot\n+new results\n    1     1 \u{2502} one\n    3       \u{2502}-3\n          3 \u{2502}+three\n\nthread 'snaps' (9) panicked at /home/me/.cargo/registry/src/i/insta-1/src/runtime.rs:734:13:\nsnapshot assertion for 'snaps' failed in line 3\n";
	assert_eq!(
		PanicText::read(output, "snaps"),
		text(
			&["-3", "+three"],
			Some("snapshot assertion for 'snaps' failed in line 3"),
			vec![
				place(
					"/home/me/.cargo/registry/src/i/insta-1/src/runtime.rs",
					734,
					Some(13)
				),
				place("src/lib.rs", 3, None),
				place(
					"/home/me/.cargo/registry/src/i/insta-1/src/runtime.rs",
					734,
					Some(13)
				),
			]
		)
	);
}

#[test]
fn output_without_a_panic() {
	assert_eq!(PanicText::read("nothing\n", "a"), PanicText::default());
	assert_eq!(
		PanicText::read("x\nError: \"nope\"\n more\n\nrest\n", "a"),
		text(&[" more"], Some("Error: \"nope\""), Vec::new())
	);
	assert_eq!(
		PanicText::read(
			"note: test did not panic as expected at src/lib.rs:13:29\n",
			"a"
		),
		text(
			&[],
			Some("it did not panic as expected"),
			vec![place("src/lib.rs", 13, Some(29))]
		)
	);
}

#[test]
fn line_that_only_looks_like_a_panic_is_ignored() {
	assert_eq!(
		PanicText::read(
			"he panicked at the disco\nthread 'a' panicked at nowhere\nx\n",
			"a"
		),
		text(&[], Some("x"), Vec::new())
	);
}
