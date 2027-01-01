use std::fs;
use std::path::PathBuf;
use std::time::{Duration, SystemTime};

use tree::Stamp;

use crate::test_support::Sandbox;
use crate::{Access, Role, StampTable, Trace, used_list};

const MUCH_LATER: Duration = Duration::from_secs(4_000_000_000);

#[test]
fn used_path_is_what_the_program_named_and_did_not_write() {
	let mut sandbox = Sandbox::new().ignore("target");
	sandbox.write("real/a", "1");
	sandbox.write("made/a", "1");
	sandbox.write("target/a", "1");
	sandbox.link("real", "link");
	sandbox.write(".git/HEAD", "1");
	sandbox.set_role(".git/HEAD", Role::Repository);
	let named = |name: &str| sandbox.path(name);
	let followed = Stamp::of(&fs::metadata(named("real/a")).unwrap());
	let head = Stamp::of(&fs::metadata(named(".git/HEAD")).unwrap());
	let trace = Trace {
		access_map: [
			(named(".git/HEAD"), Access::Read),
			(named("link/a"), Access::Stat),
			(named("made"), Access::List),
			(named("made/a"), Access::Absent),
			(named("none"), Access::Absent),
			(named("target/a"), Access::Read),
		]
		.into(),
		first_own_map: [(named("link/a"), followed)].into(),
		first_seen_map: [(named(".git/HEAD"), head), (named("link/a"), followed)].into(),
		written_set: [named("made/a")].into(),
		..Trace::default()
	};
	let used_by_a_run_of = |started| sandbox.with_place(|place| used_list(&trace, started, place));
	let later = SystemTime::UNIX_EPOCH.checked_add(MUCH_LATER).unwrap();
	let used = || used_by_a_run_of(later);
	let moved = || StampTable::default().moved_list(&used(), 2);

	let path_list: Vec<PathBuf> = used().into_iter().map(|one| one.path).collect();
	assert_eq!(
		path_list,
		[named(".git/HEAD"), named("link/a"), named("none")]
	);
	assert_eq!(moved().len(), 0);
	let young_list = used_by_a_run_of(SystemTime::UNIX_EPOCH);
	assert_eq!(
		StampTable::default().moved_list(&young_list, 2),
		[named(".git/HEAD"), named("link/a")]
	);
	sandbox.write("other/a", "1");
	sandbox.link("other", "link");
	assert_eq!(moved(), [named("link/a")]);
}
