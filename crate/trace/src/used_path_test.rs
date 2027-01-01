use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

use tree::Stamp;

use crate::test_support::Sandbox;
use crate::{Access, Role, StampTable, Trace, used_list};

#[test]
fn used_path_is_what_the_program_named_and_did_not_write() {
	let mut sandbox = Sandbox::new().ignore("target");
	sandbox.write("real/a", "1");
	sandbox.write("made/a", "1");
	sandbox.write("target/a", "1");
	sandbox.link("real", "link");
	sandbox.set_role(".git/HEAD", Role::Repository);
	let named = |name: &str| sandbox.path(name);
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
		written_set: [named("made/a")].into(),
		..Trace::default()
	};
	let followed = Stamp::of(&fs::metadata(named("real/a")).unwrap());
	let first_seen_map: BTreeMap<PathBuf, Stamp> = [(named("link/a"), followed)].into();
	let used = || sandbox.with_place(|place| used_list(&trace, &first_seen_map, place));
	let moved = || StampTable::default().moved_list(&used(), 2);

	let path_list: Vec<PathBuf> = used().into_iter().map(|one| one.path).collect();
	assert_eq!(path_list, [named("link/a"), named("none")]);
	assert_eq!(moved().len(), 0);
	sandbox.write("other/a", "1");
	sandbox.link("other", "link");
	assert_eq!(moved(), [named("link/a")]);
}
