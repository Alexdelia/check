use std::ffi::OsStr;
use std::fs;
use std::os::unix::ffi::OsStrExt as _;
use std::os::unix::fs::symlink;
use std::os::unix::net::UnixListener;
use std::path::Path;

use capture::{Call, Capture as _, System};

use crate::test_support::{Repository, file, tree_of};
use crate::{Entry, EntryKind};

fn link(target: &str) -> Entry {
	Entry {
		kind: EntryKind::Symlink,
		..file(target)
	}
}

#[test]
fn symlink_is_its_target_even_dangling() {
	let repository = Repository::new();
	repository.write("folder/file", "1");
	symlink("folder", repository.path("clean")).unwrap();
	symlink("folder", repository.path("changed")).unwrap();
	repository.commit("one");
	fs::remove_file(repository.path("changed")).unwrap();
	symlink("nowhere", repository.path("changed")).unwrap();
	symlink("folder/file", repository.path("untracked")).unwrap();
	assert_eq!(
		repository.worktree_tree(),
		tree_of(&[
			("changed", link("nowhere")),
			("clean", link("folder")),
			("folder/file", file("1")),
			("untracked", link("folder/file")),
		])
	);
}

#[test]
fn any_byte_is_allowed_in_a_path() {
	let repository = Repository::new();
	let name_list: [&[u8]; 6] = [
		b"with space",
		b"with\nnewline",
		b"-leading",
		b"raw\xff",
		b"tab\there",
		b" ? odd",
	];
	for name in name_list {
		for prefix in ["tracked", "untracked"] {
			let folder = repository.path(prefix);
			fs::create_dir_all(&folder).unwrap();
			fs::write(folder.join(OsStr::from_bytes(name)), "1").unwrap();
		}
	}
	repository.run(&["add", "tracked"]);
	repository.commit_index("one");
	for name in name_list {
		let changed = repository.path("tracked").join(OsStr::from_bytes(name));
		fs::write(changed, "2").unwrap();
	}
	let tree = repository.worktree_tree();
	assert_eq!(tree.len(), 12);
	for raw_name in name_list {
		let name = OsStr::from_bytes(raw_name);
		assert_eq!(tree.get(&Path::new("tracked").join(name)), Some(&file("2")));
		assert_eq!(
			tree.get(&Path::new("untracked").join(name)),
			Some(&file("1"))
		);
	}
}

#[test]
fn file_replaced_by_a_folder_and_folder_replaced_by_a_symlink() {
	let repository = Repository::new();
	repository.write("file", "1");
	repository.write("folder/a", "1");
	repository.write("overlooked/a", "1");
	repository.commit("one");
	repository.run(&["update-index", "--assume-unchanged", "overlooked/a"]);
	fs::remove_file(repository.path("file")).unwrap();
	repository.write("file/below", "2");
	for name in ["folder", "overlooked"] {
		let moved = repository.outside(name);
		fs::rename(repository.path(name), &moved).unwrap();
		symlink(&moved, repository.path(name)).unwrap();
	}
	let target = |name: &str| link(repository.outside(name).to_str().unwrap());
	assert_eq!(
		repository.worktree_tree(),
		tree_of(&[
			("file/below", file("2")),
			("folder", target("folder")),
			("overlooked", target("overlooked")),
		])
	);
}

#[test]
fn folder_replaced_by_a_symlink_to_itself_is_a_symlink() {
	let repository = Repository::new();
	repository.write("folder/a", "1");
	repository.commit("one");
	fs::remove_dir_all(repository.path("folder")).unwrap();
	symlink("folder", repository.path("folder")).unwrap();
	assert_eq!(
		repository.worktree_tree(),
		tree_of(&[("folder", link("folder"))])
	);
}

#[test]
fn folder_without_the_right_to_enter_is_an_error_naming_the_file() {
	let repository = Repository::new();
	repository.write("folder/a", "1");
	repository.commit("one");
	repository.set_mode("folder", 0o600);
	let outcome = repository.git().worktree_tree();
	repository.set_mode("folder", 0o700);
	let error = outcome.unwrap_err().to_string();
	assert!(error.starts_with("`folder/a`: "), "{error}");
}

#[test]
fn sockets_and_fifos_are_skipped() {
	let repository = Repository::new();
	repository.write("replaced", "1");
	repository.write("kept", "1");
	repository.commit("one");
	fs::remove_file(repository.path("replaced")).unwrap();
	let mkfifo =
		Call::new("mkfifo", repository.root()).argument_list(["replaced", "untracked-fifo"]);
	assert!(System.run(&mkfifo).unwrap().passed());
	let _listener = UnixListener::bind(repository.path("untracked-socket")).unwrap();
	assert_eq!(repository.worktree_tree(), tree_of(&[("kept", file("1"))]));
}

#[test]
fn unreadable_file_is_an_error_naming_it() {
	let repository = Repository::new();
	repository.write("folder/secret", "1");
	repository.set_mode("folder/secret", 0o000);
	let error = repository.git().worktree_tree().unwrap_err();
	assert!(
		error.to_string().starts_with("`folder/secret`: "),
		"{error}"
	);
}

#[test]
fn unreadable_folder_is_an_error_naming_it() {
	let repository = Repository::new();
	repository.write("folder/tracked", "1");
	repository.commit("one");
	repository.write("folder/tracked", "2");
	repository.set_mode("folder", 0o000);
	let outcome = repository.git().worktree_tree();
	repository.set_mode("folder", 0o755);
	let error = outcome.unwrap_err().to_string();
	assert!(
		error.contains("could not open directory 'folder/'"),
		"{error}"
	);
}

#[test]
fn untracked_nested_repository_is_skipped() {
	let repository = Repository::new();
	repository.write("file", "1");
	repository.write("nested/file", "1");
	repository.write("empty/file", "1");
	let nested = repository.path("nested");
	repository.run_in(&nested, &["init", "--quiet"]);
	repository.run_in(&nested, &["add", "--all"]);
	repository.run_in(&nested, &["commit", "--quiet", "--message", "one"]);
	repository.run_in(&repository.path("empty"), &["init", "--quiet"]);
	assert_eq!(repository.worktree_tree(), tree_of(&[("file", file("1"))]));
}
