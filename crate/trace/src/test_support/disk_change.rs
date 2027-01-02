use std::fs;
use std::os::unix::fs::PermissionsExt as _;

use proptest::prelude::{Just, Strategy, prop_oneof};
use proptest::sample::select;

use crate::Access;
use crate::test_support::Sandbox;
use crate::unread_state::is_missing;

pub(crate) const NAME_LIST: [&str; 7] = ["a", "b", "d", "d/a", "d/b", "../a", "../d/a"];

pub(crate) const NOTHING: &str = "None absent";

#[derive(Clone, Copy, Debug)]
pub(crate) enum Change {
	Age(&'static str),
	Folder(&'static str),
	Link(&'static str, &'static str),
	Mode(&'static str),
	Remove(&'static str),
	Rename(&'static str, &'static str),
	Write(&'static str, &'static str),
}

impl Change {
	pub(crate) fn apply(self, sandbox: &Sandbox) {
		match self {
			Self::Age(name) if sandbox.path(name).is_file() => sandbox.age(name, 7),
			Self::Folder(name) => {
				let _: Option<()> = fs::create_dir_all(sandbox.path(name)).ok();
			}
			Self::Link(target, name) if fs::symlink_metadata(sandbox.path(name)).is_err() => {
				let place = sandbox.path(name);
				if place.parent().unwrap().is_dir() {
					sandbox.link(target, name);
				}
			}
			Self::Mode(name) if sandbox.path(name).is_file() => sandbox.mode(name, 0o755),
			Self::Remove(name) => {
				let path = sandbox.path(name);
				let _: Option<()> = fs::remove_file(&path)
					.or_else(|_| fs::remove_dir_all(&path))
					.ok();
			}
			Self::Rename(from, to) => {
				let _: Option<()> = fs::rename(sandbox.path(from), sandbox.path(to)).ok();
			}
			Self::Write(name, text) => {
				let _: Option<()> = fs::write(sandbox.path(name), text).ok();
			}
			Self::Age(_) | Self::Link(..) | Self::Mode(_) => {}
		}
	}
}

pub(crate) fn change() -> impl Strategy<Value = Change> {
	let any_name = || select(NAME_LIST.as_slice());
	prop_oneof![
		any_name().prop_map(Change::Age),
		any_name().prop_map(Change::Folder),
		(select(["a", "b", "d", "none"].as_slice()), any_name())
			.prop_map(|(target, name)| Change::Link(target, name)),
		any_name().prop_map(Change::Mode),
		any_name().prop_map(Change::Remove),
		(any_name(), any_name()).prop_map(|(from, to)| Change::Rename(from, to)),
		(any_name(), prop_oneof![Just("1"), Just("2")])
			.prop_map(|(name, text)| Change::Write(name, text)),
	]
}

pub(crate) fn look(sandbox: &Sandbox, name: &str, wish: Access) -> Access {
	match fs::metadata(sandbox.path(name)) {
		Err(error) if is_missing(&error) => Access::Absent,
		Err(_) => Access::Stat,
		Ok(found) if wish == Access::List && !found.is_dir() => Access::Read,
		Ok(_) => wish,
	}
}

pub(crate) fn answer_list(sandbox: &Sandbox, name_list: &[(&str, Access)]) -> Vec<String> {
	name_list
		.iter()
		.map(|(name, access)| {
			let path = sandbox.path(name);
			let link = fs::read_link(&path).ok();
			let state = match fs::metadata(&path) {
				Err(error) if is_missing(&error) => "absent".to_owned(),
				Err(_) => "refused".to_owned(),
				Ok(found) if found.is_dir() && *access == Access::List => {
					let mut entry_list: Vec<String> = fs::read_dir(&path)
						.unwrap()
						.flatten()
						.map(|entry| format!("{entry:?} {kind:?}", kind = entry.file_type()))
						.collect();
					entry_list.sort_unstable();
					entry_list.concat()
				}
				Ok(found) if found.is_dir() => "folder".to_owned(),
				Ok(found) => {
					let text = fs::read_to_string(&path).unwrap();
					let mode = found.permissions().mode();
					format!("{text} {program}", program = mode & 0o111 != 0)
				}
			};
			format!("{link:?} {state}")
		})
		.collect()
}
