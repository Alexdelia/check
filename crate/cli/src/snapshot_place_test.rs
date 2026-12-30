use std::fs;
use std::os::unix::fs::symlink;
use std::path::PathBuf;
use std::slice::from_ref;

use app::Exit;
use tempfile::TempDir;
use workspace::CacheFolder;

use crate::snapshot_place::{known_root_list, verify_snapshot, with_snapshot_apart};

struct Place {
	folder: TempDir,
}

impl Place {
	fn cache(&self) -> CacheFolder {
		CacheFolder::new(self.path("project/.git/check"))
	}

	fn new() -> Self {
		let folder = tempfile::tempdir().expect("no temporary folder");
		for name in ["outside", "project/.git/check", "project/.tmp"] {
			fs::create_dir_all(folder.path().join(name)).expect("no folder");
		}
		Self { folder }
	}

	fn path(&self, name: &str) -> PathBuf {
		self.folder.path().join(name)
	}
}

#[test]
fn copy_of_a_commit_is_kept_out_of_every_worktree() {
	let place = Place::new();
	symlink(place.path("project/.tmp"), place.path("link")).expect("no link");
	let inside_list = [place.path("project/.tmp/copy"), place.path("link/copy")];
	let outside = place.path("outside/copy");
	let root_list = [inside_list.as_slice(), from_ref(&outside)].concat();

	let apart = with_snapshot_apart(place.cache(), &root_list);

	assert_eq!(apart.snapshot_root(), Some(outside.as_path()));
	verify_snapshot(&apart, &root_list[0]).expect("refused");
	assert_eq!(known_root_list(&apart, &root_list), [outside]);
	let nowhere = with_snapshot_apart(place.cache(), &inside_list);
	assert_eq!(nowhere.snapshot_root(), None);
	let refusal = verify_snapshot(&nowhere, &place.path("project/.tmp")).expect_err("accepted");
	assert_eq!(refusal.exit, Exit::CantCreate);
	assert!(refusal.message.contains("project/.tmp"), "{refusal:?}");
}

#[test]
fn cache_outside_of_a_worktree_keeps_its_own_copies() {
	let place = Place::new();
	let cache = CacheFolder::new(place.path("outside/cache"));
	let known = with_snapshot_apart(cache.clone(), &[place.path("project/.tmp/copy")]);
	assert_eq!(known, cache);
	verify_snapshot(&known, &place.path("project/.tmp")).expect("refused");
}

#[test]
fn folder_of_somebody_else_is_never_cleaned() {
	let place = Place::new();
	symlink(place.path("outside"), place.path("copy")).expect("no link");
	assert_eq!(
		known_root_list(&place.cache(), &[place.path("copy")]),
		Vec::<PathBuf>::new()
	);
}
