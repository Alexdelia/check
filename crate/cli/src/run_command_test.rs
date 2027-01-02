use std::collections::BTreeMap;
use std::fs;

use app::Exit;

use crate::process_host::ProcessHost;
use crate::run_command::{cut_rule, prepared};
use crate::test_support::parsed::run;

#[test]
fn run_by_hand_ends_5_seconds_after_the_first_failure() {
	let second = |word_list: &[&str]| {
		let rule = cut_rule(&run(word_list));
		(
			rule.after_failure.map(|wait| wait.as_secs()),
			rule.limit.map(|limit| limit.as_secs()),
		)
	};
	assert_eq!(second(&[]), (Some(5), None));
	assert_eq!(
		second(&["clippy", "--within", "100s"]),
		(Some(5), Some(100))
	);
	assert_eq!(second(&["--fail-fast"]), (Some(0), None));
	assert_eq!(second(&["--full", "--fail-fast"]), (Some(0), None));
	for word in ["--full", "--force", "--no-fail-fast"] {
		assert_eq!(second(&[word]), (None, None), "{word}");
	}
}

#[test]
fn commit_without_a_place_for_its_copy_is_refused_and_the_disk_is_judged() {
	let place = tempfile::tempdir().expect("no temporary folder");
	let project = place.path().join("project");
	let inside = project.join(".tmp");
	for folder in [&project.join(".git"), &inside] {
		fs::create_dir_all(folder).expect("no folder");
	}
	let mut host = ProcessHost::found_in(project.clone());
	host.caller.variable_map =
		BTreeMap::from([("CHECK_CACHE_DIR".into(), project.join(".cache").into())]);
	host.snapshot_root_list = vec![inside.join("copy")];
	host.temporary = inside;

	for word_list in [["--staged"].as_slice(), &["--commit", "HEAD"]] {
		let refusal = prepared(&run(word_list), &host, &[]).expect_err("accepted");
		assert_eq!(refusal.exit, Exit::CantCreate);
	}
	assert_eq!(
		host.cache_for_commit().expect_err("accepted").exit,
		Exit::CantCreate
	);
	let (cache, _) = prepared(&run(&[]), &host, &[]).expect("refused");
	assert_eq!(cache.snapshot_root(), None);
}
