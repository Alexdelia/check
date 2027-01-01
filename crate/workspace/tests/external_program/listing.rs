use std::fs;
use std::os::unix::fs::MetadataExt as _;
use std::path::PathBuf;

use workspace::{BaseRule, OpenRequest};

use crate::sandbox::{PLAIN, Sandbox, based, worktree};

fn listing_file(sandbox: &Sandbox) -> Option<PathBuf> {
	let folder = sandbox
		.host()
		.repository(&sandbox.root.join(".git"))
		.listing(&sandbox.root);
	let entry = fs::read_dir(folder).ok()?.next()?;
	Some(entry.unwrap().path())
}

fn committed() -> Sandbox {
	let sandbox = Sandbox::new();
	sandbox.write("check.toml", PLAIN);
	sandbox.write("a/b.txt", "b");
	sandbox.commit("first");
	sandbox
}

#[test]
fn listing_is_kept_until_a_forced_run_asks_git() {
	let sandbox = committed();
	let mut first = sandbox.ready(&worktree());
	while listing_file(&sandbox).is_none() {
		first = sandbox.ready(&worktree());
	}
	let file = listing_file(&sandbox).unwrap();
	let inode = fs::metadata(&file).unwrap().ino();

	let second = sandbox.ready(&worktree());
	assert_eq!(second.listing, first.listing);
	assert_eq!(second.disk().unwrap(), first.listing);
	assert_eq!(fs::metadata(&file).unwrap().ino(), inode);

	let spare = sandbox.root.join(".git/spare");
	fs::hard_link(&file, &spare).unwrap();
	let forced = sandbox.ready(&OpenRequest {
		is_forced: true,
		..worktree()
	});
	assert_eq!(forced.listing, first.listing);
	assert_ne!(fs::metadata(&file).unwrap().ino(), inode);
}

#[test]
fn tree_of_the_base_is_kept_under_its_commit() {
	let sandbox = committed();
	sandbox.run(&["switch", "--quiet", "--create", "side"]);
	sandbox.write("new.txt", "new");
	let first = sandbox.ready(&based(BaseRule::Revision("main".to_owned())));
	let folder = sandbox.host().repository(&sandbox.root.join(".git")).tree();
	let commit = sandbox.git(&["rev-parse", "main"]);
	assert!(folder.join(commit.trim()).is_file());

	let second = sandbox.ready(&based(BaseRule::Revision("main".to_owned())));
	assert_eq!(second.base.unwrap().tree, first.base.unwrap().tree);
}
