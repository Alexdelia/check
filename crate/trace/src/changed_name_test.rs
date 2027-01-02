use std::fs::{Metadata, read_to_string};
use std::path::{Path, PathBuf};

use crate::test_support::Sandbox;
use crate::used_name::{NameKind, UsedName};
use crate::{Access, ChangedName, Place, RecordedInput, Role};

#[test]
fn changed_name_tells_what_kind_of_thing_changed() {
	let path = || PathBuf::from("x");
	for (kind, access, wanted) in [
		(
			NameKind::Address,
			Access::Stat,
			ChangedName::Address("x".into()),
		),
		(NameKind::Path, Access::Absent, ChangedName::Path(path())),
		(NameKind::Path, Access::List, ChangedName::Listed(path())),
		(NameKind::Path, Access::Read, ChangedName::Path(path())),
		(NameKind::Path, Access::Stat, ChangedName::LookedAt(path())),
		(
			NameKind::Program,
			Access::Stat,
			ChangedName::Program("x".into()),
		),
		(NameKind::Target, Access::Stat, ChangedName::Path(path())),
	] {
		assert_eq!(
			ChangedName::new(UsedName::new(kind, path()), Some(access)),
			wanted
		);
	}
}

#[test]
fn every_changed_name_of_a_record_is_told() {
	let sandbox = Sandbox::new();
	sandbox.write("a", "1");
	sandbox.write("b", "1");
	sandbox.write("c", "1");
	let root = sandbox.path("");
	let role = |path: &Path, _| Role::Environment(path.to_path_buf());
	let content = |path: &Path, _: &Metadata| read_to_string(path);
	let place = Place::new(&root, &role, &content);
	let used_list: Vec<(PathBuf, Access)> = ["a", "b", "c"]
		.map(|name| (sandbox.path(name), Access::Read))
		.into();
	let recorded = RecordedInput::of_path_list(&used_list, &place).unwrap();
	sandbox.write("a", "2");
	sandbox.write("c", "2");
	let told = recorded.changed_name_list(&place).unwrap();
	assert_eq!(told.len(), 2);
	assert!(told.iter().all(|name| matches!(name, ChangedName::Path(_))));
}
