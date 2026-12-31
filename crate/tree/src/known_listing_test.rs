use std::fs;
use std::path::Path;
use std::thread;
use std::time::Duration;

use crate::test_support::KnownWorktree;

const LATER: Duration = Duration::from_secs(10);

fn worktree() -> KnownWorktree {
	let known = KnownWorktree::new();
	let repository = &known.repository;
	repository.write(".gitignore", "*.log\n");
	repository.write("source/one.rs", "one");
	repository.commit("first");
	repository.write("source/noise.log", "noise");
	repository.write("source/untracked.rs", "untracked");
	known
}

#[test]
fn git_is_not_started_when_nothing_changed() {
	assert_eq!(worktree().command_list(|| {}), [""; 0]);
}

#[test]
fn git_is_not_started_for_a_known_file() {
	let known = worktree();
	let command_list = known.command_list(|| {
		known.repository.write("source/one.rs", "edited");
		known.repository.write("source/untracked.rs", "edited");
		fs::remove_file(known.repository.path("source/noise.log")).unwrap();
	});
	assert_eq!(command_list, [""; 0]);
}

#[test]
fn git_is_asked_once_about_new_names_only() {
	let known = worktree();
	let command_list = known.command_list(|| {
		known.repository.write("source/new.rs", "new");
		known.repository.write("source/new.log", "new");
	});
	let [command] = command_list.as_slice() else {
		panic!("{command_list:?}");
	};
	assert!(command.contains(" status "), "{command}");
	let mut name_list: Vec<&str> = command.split(" -- ").nth(1).unwrap().split(' ').collect();
	name_list.sort_unstable();
	assert_eq!(
		name_list,
		[
			":(top,literal)source/new.log",
			":(top,literal)source/new.rs"
		]
	);
}

#[test]
fn tracked_file_in_an_ignored_folder_does_not_end_the_memory() {
	let known = worktree();
	known.repository.write(".gitignore", "build/\n");
	known.repository.write("build/a.o", "a");
	known.repository.write("build/b.o", "b");
	known.repository.run(&["add", "--force", "build/a.o"]);
	assert_eq!(known.command_list(|| {}), [""; 0]);
}

#[test]
fn memory_with_a_flipped_byte_is_not_believed() {
	let known = worktree();
	let git = known.repository.git();
	let wanted = known.settled(&git);
	let whole = fs::read(known.memory()).unwrap();
	for position in (0..whole.len()).step_by(whole.len().div_ceil(8)) {
		let mut broken = whole.clone();
		broken[position] ^= 1;
		let command_list = known.command_list(|| fs::write(known.memory(), &broken).unwrap());
		assert!(
			command_list
				.iter()
				.any(|command| command.contains(" status ")),
			"byte {position}"
		);
	}
	assert_eq!(known.settled(&git), wanted);
}

#[test]
fn git_is_asked_when_a_file_system_is_not_local() {
	let known = worktree();
	let git = known.repository.git();
	drop(known.settled(&git));
	fs::remove_file(known.memory()).unwrap();
	let before = known.repository.capture().call_list().len();
	let listing = known.listing_by(&git, LATER, &|_| false);
	assert_eq!(listing, git.worktree_tree().unwrap());
	assert!(known.repository.capture().call_list().len() > before);
	assert_eq!(listing.stamp(Path::new("source/one.rs")), None);
	assert!(!known.memory().exists());
}

#[test]
fn memory_is_not_kept_while_a_folder_or_a_rule_is_young() {
	for (name, content) in [("source/new.rs", "new"), (".gitignore", "*.old\n")] {
		let known = worktree();
		let git = known.repository.git();
		while !known.memory().exists() {
			drop(known.listing_by(&git, Duration::ZERO, &|_| true));
		}
		fs::remove_file(known.memory()).unwrap();
		known.repository.write(name, content);
		drop(known.listing_when_written(&git, name));
		assert!(!known.memory().exists(), "{name}");
		drop(known.settled(&git));
		assert!(known.memory().exists(), "{name}");
	}
}

#[test]
fn stamp_is_told_for_an_old_file_of_every_kind() {
	let known = worktree();
	known.repository.write("source/one.rs", "edited");
	let git = known.repository.git();
	let young = known.listing_when_written(&git, "source/one.rs");
	assert_eq!(young.stamp(Path::new("source/one.rs")), None);
	for later in ["asked", "remembered"] {
		let listing = known.settled(&git);
		for path in [".gitignore", "source/one.rs", "source/untracked.rs"] {
			assert!(listing.stamp(Path::new(path)).is_some(), "{later}: {path}");
		}
		assert_eq!(listing.stamp(Path::new("absent")), None);
	}
}

#[test]
fn runs_at_once_share_the_memory() {
	let known = worktree();
	known.repository.write("source/new.rs", "new");
	let wanted = known.repository.git().worktree_tree().unwrap();
	thread::scope(|scope| {
		for _ in 0_i32..4_i32 {
			drop(scope.spawn(|| {
				let git = known.repository.git();
				for _ in 0_i32..4_i32 {
					assert_eq!(known.settled(&git), wanted);
				}
			}));
		}
	});
}
