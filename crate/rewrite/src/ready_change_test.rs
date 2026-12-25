use std::fs::{self, OpenOptions, Permissions};
use std::io::{Seek as _, SeekFrom, Write as _};
use std::os::unix::fs::{MetadataExt as _, PermissionsExt as _, symlink};
use std::path::Path;

use crate::ready_change::ReadyChange;
use crate::test_support::project::Project;
use crate::{Applied, FileChange};

fn change() -> FileChange {
	FileChange {
		content: b"FORMATTED\n".to_vec(),
		judged: b"judged\n".to_vec(),
		path: "a.lua".into(),
	}
}

fn project() -> Project {
	Project::new(&[("a.lua", "judged\n")])
}

fn ready<'change>(change: &'change FileChange, project: &Project) -> ReadyChange<'change> {
	ReadyChange::new(
		change,
		project.place(),
		&project.place().ledger.page().unwrap(),
	)
	.unwrap()
	.continue_value()
	.unwrap()
}

#[test]
fn edit_made_while_the_draft_is_written_survives() {
	let edit_list: [fn(&Project); 4] = [
		|project| project.write("a.lua", "mine\n"),
		|project| {
			project.write("saved", "mine\n");
			fs::rename(project.root().join("saved"), project.root().join("a.lua")).unwrap();
		},
		|project| {
			project.write("saved", "judged\n");
			fs::rename(project.root().join("saved"), project.root().join("a.lua")).unwrap();
		},
		|project| {
			fs::remove_file(project.root().join("a.lua")).unwrap();
			project.write("other", "judged\n");
			symlink("other", project.root().join("a.lua")).unwrap();
		},
	];
	for edit in edit_list {
		let project = project();
		let change = change();
		let ready = ready(&change, &project);
		edit(&project);
		let edited = project.read("a.lua");

		assert!(ready.replace().unwrap().is_none());

		assert_eq!(project.read("a.lua"), edited);
		assert!(
			project
				.name_list("")
				.iter()
				.all(|name| !name.to_string_lossy().starts_with(".check-"))
		);
	}
}

#[test]
fn file_removed_while_the_draft_is_written_is_not_made_again() {
	let project = project();
	let change = change();
	let ready = ready(&change, &project);
	fs::remove_file(project.root().join("a.lua")).unwrap();

	assert!(ready.replace().unwrap().is_none());
	assert_eq!(project.name_list("").len(), 0);
}

#[test]
fn edit_in_place_at_the_very_moment_of_the_rename_is_put_back() {
	let project = project();
	let change = change();
	let mut editor = OpenOptions::new()
		.write(true)
		.open(project.root().join("a.lua"))
		.unwrap();
	let ready = ready(&change, &project);
	let replaced = ready.replace().unwrap().unwrap();
	editor.set_len(0).unwrap();

	assert_eq!(replaced.settle().unwrap(), Applied::Moved);
	let _: u64 = editor.seek(SeekFrom::Start(0)).unwrap();
	editor.write_all(b"mine\n").unwrap();

	assert_eq!(project.read("a.lua"), b"mine\n");
	assert_eq!(project.name_list(""), [Path::new("a.lua")]);
}

#[test]
fn mode_given_while_the_draft_is_written_is_kept() {
	let project = project();
	let change = change();
	let ready = ready(&change, &project);
	let place = project.root().join("a.lua");
	fs::set_permissions(&place, Permissions::from_mode(0o755)).unwrap();

	assert_eq!(
		ready.replace().unwrap().unwrap().settle().unwrap(),
		Applied::Written
	);
	assert_eq!(fs::metadata(&place).unwrap().mode() & 0o777, 0o755);
}

#[test]
fn change_given_up_half_way_leaves_nothing() {
	let project = project();
	let change = change();

	drop(ready(&change, &project));

	assert_eq!(project.read("a.lua"), b"judged\n");
	assert_eq!(project.name_list(""), [Path::new("a.lua")]);
}
