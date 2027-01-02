use std::collections::BTreeMap;
use std::path::PathBuf;

use clock::ManualClock;
use futures::executor::block_on;
use jiff::Timestamp;
use policy::Policy;
use tree::ByteRule;

use crate::test_support::answer::printed;
use crate::test_support::format_case::{FormatCase, file_list};
use crate::test_support::project::Project;
use crate::test_support::scripted_step::ScriptedStep;
use crate::{PolicyTask, Repair, RepairRequest, Unsettled, UnsettledCause, repair};

fn formatted(name: &str, judged: &[u8], content: &[u8]) -> Repair {
	let project = Project::new(&[]);
	project.write(name, judged);
	let step = ScriptedStep::new(|_| printed(content));
	let reader = project.reader();
	FormatCase::stdin(&["tidy"]).named("tidy").requested(
		&project,
		&step,
		&reader,
		&file_list(&[name]),
		|format| {
			block_on(repair(&RepairRequest {
				clock: &ManualClock::at(Timestamp::UNIX_EPOCH),
				format_list: &[*format],
				held_map: &BTreeMap::new(),
				policy_list: &[],
				reader: &reader,
				thread_count: 1,
			}))
		},
	)
}

fn unsettled(cause: UnsettledCause, name: &str, path: &str) -> Unsettled {
	Unsettled {
		cause,
		name_list: vec![name.to_owned()],
		path: path.into(),
	}
}

#[test]
fn formatter_changes_text_into_text_only() {
	for (name, judged, content) in [
		(
			"latin",
			b"caf\xe9  \n".as_slice(),
			"caf\u{fffd}\n".as_bytes(),
		),
		("wide", b"\xff\xfea\0 \0\n\0", b"\xff\xfea\0\n\0"),
		("late", b"a \n\0", b"a\n\0"),
		("text", b"a \n", b"a\0\n"),
		("logo.pdf", b"%PDF-1.4 \n", b"%PDF-1.4\n"),
	] {
		let repair = formatted(name, judged, content);

		assert_eq!(repair.change_list, [], "{name}");
		assert_eq!(
			repair.unsettled_list,
			[unsettled(UnsettledCause::NotText, "tidy", name)]
		);
	}
	for name in ["text", "a.sig"] {
		assert_eq!(
			formatted(name, b"a \n", b"a\n").change_list.len(),
			1,
			"{name}"
		);
	}
	assert_eq!(formatted("same", b"\xff\n", b"\xff\n"), Repair::default());
	assert_eq!(
		unsettled(UnsettledCause::NotText, "tidy", "a").message(),
		"not repaired: tidy would change a file that is not UTF-8 or holds control characters"
	);
}

#[test]
fn bytes_git_keeps_are_never_changed() {
	let project = Project::new(&[
		("clean", "a\n"),
		("free", "a"),
		("held", "a"),
		("store", "a"),
	]);
	let path_list = ["clean", "free", "held", "store"]
		.map(PathBuf::from)
		.to_vec();

	let repair = block_on(repair(&RepairRequest {
		clock: &ManualClock::at(Timestamp::UNIX_EPOCH),
		format_list: &[],
		held_map: &BTreeMap::from(
			[
				("clean", ByteRule::Exact),
				("held", ByteRule::Exact),
				("store", ByteRule::VersionStore),
			]
			.map(|(name, rule)| (PathBuf::from(name), rule)),
		),
		policy_list: &[PolicyTask {
			path_list,
			policy: Policy::FinalNewline,
			state_map: BTreeMap::new(),
		}],
		reader: &project.reader(),
		thread_count: 1,
	}));

	assert_eq!(repair.change_list, [project.change("free", "a", "a\n")]);
	let held = unsettled(UnsettledCause::Held, "final-newline", "held");
	let store = unsettled(UnsettledCause::VersionStore, "final-newline", "store");
	assert_eq!(
		[held.message(), store.message()],
		[
			"not repaired: its git attribute -text keeps its bytes from final-newline, correct it by hand or `exclude` it",
			"not repaired: final-newline would change the store of a version control system",
		]
	);
	assert_eq!(repair.unsettled_list, [held, store]);
}
