use std::path::PathBuf;

use crate::test_support::Sandbox;
use crate::{Access, Role, Trace, foreign_input};

fn found(sandbox: &Sandbox, name: &str, access: Access) -> Option<String> {
	let trace = Trace {
		access_map: [(PathBuf::from(sandbox.outside(name)), access)].into(),
		..Trace::default()
	};
	sandbox
		.with_place(|place| foreign_input(&trace, place))
		.unwrap()
		.map(|path| path.display().to_string())
}

#[test]
fn file_of_the_worktree_with_other_content_is_foreign_when_read_or_looked_at() {
	let mut sandbox = Sandbox::new();
	sandbox.write("same.py", "1");
	sandbox.write("../wt/same.py", "1");
	sandbox.write("other.py", "1");
	sandbox.write("../wt/other.py", "2");
	sandbox.write("../wt/new.py", "1");
	sandbox.folder("../wt/folder");
	for name in ["same.py", "other.py", "new.py", "folder", "none.py"] {
		sandbox.set_role(&format!("../wt/{name}"), Role::Foreign(name.into()));
	}
	for access in [Access::Read, Access::Stat] {
		assert_eq!(found(&sandbox, "wt/same.py", access), None);
		for name in ["new.py", "other.py"] {
			assert_eq!(
				found(&sandbox, &format!("wt/{name}"), access).as_deref(),
				Some(name),
				"{access:?}"
			);
		}
	}
	assert_eq!(found(&sandbox, "wt/folder", Access::List), None);
	assert_eq!(found(&sandbox, "wt/none.py", Access::Absent), None);
}

#[test]
fn link_that_ends_in_the_worktree_is_followed() {
	let mut sandbox = Sandbox::new();
	sandbox.write("a.py", "1");
	sandbox.write("../wt/a.py", "2");
	sandbox.set_role("../wt/a.py", Role::Foreign("a.py".into()));
	sandbox.link("../wt/a.py", "entry.py");
	assert_eq!(
		found(&sandbox, "root/entry.py", Access::Stat).as_deref(),
		Some("a.py")
	);
}
