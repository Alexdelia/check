use std::ffi::OsStr;
use std::fs::{self, Permissions};
use std::io::ErrorKind;
use std::os::unix::ffi::OsStrExt as _;
use std::os::unix::fs::{MetadataExt as _, PermissionsExt as _, symlink};
use std::path::{Path, PathBuf};

use crate::test_support::project::Project;
use crate::{Applied, FileChange};

fn change(path: impl Into<PathBuf>, judged: &str, content: &str) -> FileChange {
	FileChange {
		content: content.as_bytes().to_vec(),
		judged: judged.as_bytes().to_vec(),
		path: path.into(),
	}
}

fn mode(place: &Path) -> u32 {
	fs::metadata(place).unwrap().mode() & 0o7777
}

#[test]
fn judged_file_gets_the_new_content_and_nothing_else_appears() {
	let project = Project::new(&[("sub/a.lua", "a\n")]);

	assert_eq!(
		change("sub/a.lua", "a\n", "b\n")
			.apply(project.place())
			.unwrap(),
		Applied::Written
	);

	assert_eq!(project.read("sub/a.lua"), b"b\n");
	assert_eq!(project.name_list("sub"), [Path::new("a.lua")]);
}

#[test]
fn edit_made_after_the_judgment_survives() {
	let project = Project::new(&[("a.lua", "a\nmine\n")]);

	for judged in ["a\n", "", "a\nmine"] {
		assert_eq!(
			change("a.lua", judged, "b\n")
				.apply(project.place())
				.unwrap(),
			Applied::Moved
		);
	}

	assert_eq!(project.read("a.lua"), b"a\nmine\n");
	assert_eq!(project.name_list(""), [Path::new("a.lua")]);
}

#[test]
fn partly_staged_file_keeps_its_unstaged_lines() {
	let project = Project::new(&[("a.lua", "staged\nnot staged\n")]);
	let of_the_index = change("a.lua", "staged\n", "STAGED\n");

	assert_eq!(of_the_index.apply(project.place()).unwrap(), Applied::Moved);
	assert_eq!(project.read("a.lua"), b"staged\nnot staged\n");
}

#[test]
fn symlink_is_never_written_through() {
	let project = Project::new(&[("real/a.lua", "a\n")]);
	symlink("real/a.lua", project.root().join("a.lua")).unwrap();
	symlink("real", project.root().join("sub")).unwrap();

	for path in ["a.lua", "sub/a.lua"] {
		assert_eq!(
			change(path, "a\n", "b\n").apply(project.place()).unwrap(),
			Applied::Moved,
			"{path}"
		);
	}

	assert_eq!(project.read("real/a.lua"), b"a\n");
	assert!(project.root().join("a.lua").is_symlink());
	assert_eq!(project.name_list("real"), [Path::new("a.lua")]);
}

#[test]
fn file_that_is_gone_is_not_made_again() {
	let project = Project::new(&[("kept", "a\n")]);
	fs::create_dir_all(project.root().join("folder.lua")).unwrap();

	for path in ["a.lua", "gone/a.lua", "kept/a.lua", "folder.lua", ""] {
		assert_eq!(
			change(path, "a\n", "b\n").apply(project.place()).unwrap(),
			Applied::Moved,
			"{path}"
		);
	}

	assert_eq!(project.name_list("").len(), 2);
}

#[test]
fn path_outside_of_the_project_is_refused() {
	let project = Project::new(&[]);
	let outside = project.root().with_file_name("a.lua");
	fs::write(&outside, "a\n").unwrap();

	for path in [Path::new("../a.lua"), &outside] {
		assert_eq!(
			change(path, "a\n", "b\n")
				.apply(project.place())
				.unwrap_err()
				.kind(),
			ErrorKind::InvalidInput
		);
	}

	assert_eq!(fs::read(&outside).unwrap(), b"a\n");
}

#[test]
fn mode_is_kept() {
	let project = Project::new(&[("run", "a\n")]);
	let place = project.root().join("run");
	for expected in [0o755, 0o600, 0o664] {
		project.write("run", "a\n");
		fs::set_permissions(&place, Permissions::from_mode(expected)).unwrap();

		assert_eq!(
			change("run", "a\n", "b\n").apply(project.place()).unwrap(),
			Applied::Written
		);

		assert_eq!(mode(&place), expected);
		assert_eq!(project.read("run"), b"b\n");
	}
}

#[test]
fn read_only_file_is_an_error_and_stays() {
	let project = Project::new(&[("a.lua", "a\n")]);
	let place = project.root().join("a.lua");
	fs::set_permissions(&place, Permissions::from_mode(0o444)).unwrap();

	let refused = change("a.lua", "a\n", "b\n").apply(project.place());

	assert_eq!(refused.unwrap_err().kind(), ErrorKind::PermissionDenied);
	assert_eq!(project.read("a.lua"), b"a\n");
	assert_eq!(mode(&place), 0o444);
	assert_eq!(project.name_list(""), [Path::new("a.lua")]);
}

#[test]
fn folder_that_takes_no_file_is_an_error_and_the_file_stays() {
	let project = Project::new(&[("sub/a.lua", "a\n")]);
	let folder = project.root().join("sub");
	fs::set_permissions(&folder, Permissions::from_mode(0o555)).unwrap();

	let refused = change("sub/a.lua", "a\n", "b\n").apply(project.place());
	fs::set_permissions(&folder, Permissions::from_mode(0o755)).unwrap();

	assert_eq!(refused.unwrap_err().kind(), ErrorKind::PermissionDenied);
	assert_eq!(project.read("sub/a.lua"), b"a\n");
	assert_eq!(project.name_list("sub"), [Path::new("a.lua")]);
}

#[test]
fn file_with_an_other_hard_link_is_left_alone() {
	let project = Project::new(&[("a.lua", "a\n")]);
	fs::create_dir_all(project.root().join("sub")).unwrap();
	fs::hard_link(
		project.root().join("a.lua"),
		project.root().join("sub/b.lua"),
	)
	.unwrap();

	assert_eq!(
		change("a.lua", "a\n", "b\n")
			.apply(project.place())
			.unwrap(),
		Applied::HardLinked
	);

	assert_eq!(project.read("a.lua"), b"a\n");
	assert_eq!(project.read("sub/b.lua"), b"a\n");
	assert_eq!(
		fs::metadata(project.root().join("a.lua")).unwrap().nlink(),
		2
	);
	assert_eq!(project.name_list("").len(), 2);
}

#[test]
fn each_change_of_a_list_has_its_own_end() {
	let project = Project::new(&[
		("a", "a\n"),
		("edited", "mine\n"),
		("linked", "a\n"),
		("sub/b", "a\n"),
	]);
	fs::hard_link(project.root().join("linked"), project.root().join("other")).unwrap();
	let change_list =
		["../out", "a", "edited", "linked", "sub/b"].map(|path| change(path, "a\n", "b\n"));

	let end_list: Vec<Option<Applied>> = FileChange::apply_list(&change_list, project.place())
		.into_iter()
		.map(Result::ok)
		.collect();

	assert_eq!(
		end_list,
		[
			None,
			Some(Applied::Written),
			Some(Applied::Moved),
			Some(Applied::HardLinked),
			Some(Applied::Written),
		]
	);
	assert_eq!(project.read("sub/b"), b"b\n");
	assert_eq!(project.name_list("").len(), 5);
	assert_eq!(project.name_list("sub").len(), 1);
}

#[test]
fn any_name_is_written() {
	let project = Project::new(&[]);
	let name_list: [&[u8]; 5] = [
		b"with space.lua",
		b"-a.lua",
		b"new\nline.lua",
		b"\xff\xfe.lua",
		&[b'x'; 255],
	];
	for name in name_list {
		let path = Path::new(OsStr::from_bytes(name));
		project.write(path, "a\n");

		assert_eq!(
			change(path, "a\n", "b\n").apply(project.place()).unwrap(),
			Applied::Written
		);

		assert_eq!(project.read(path), b"b\n");
	}
	assert_eq!(project.name_list("").len(), name_list.len());
}

#[test]
fn empty_file_can_be_filled_and_a_file_can_become_empty() {
	let project = Project::new(&[("a", ""), ("b", "\n")]);

	assert_eq!(
		change("a", "", "a\n").apply(project.place()).unwrap(),
		Applied::Written
	);
	assert_eq!(
		change("b", "\n", "").apply(project.place()).unwrap(),
		Applied::Written
	);

	assert_eq!(project.read("a"), b"a\n");
	assert_eq!(project.read("b"), b"");
}
