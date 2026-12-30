use std::collections::BTreeMap;
use std::fs;

use app::Exit;

use crate::process_host::ProcessHost;
use crate::run_command::prepared;
use crate::test_support::parsed::run;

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
