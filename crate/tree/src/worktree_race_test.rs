use std::io;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicUsize, Ordering};

use capture::{Call, Capture, Captured};

use crate::test_support::{Repository, file, tree_of};
use crate::{Git, GitError, Tree};

#[derive(Debug)]
struct MovedAfterStatus<'repository> {
	command: &'static [&'static str],
	remaining: AtomicUsize,
	repository: &'repository Repository,
}

#[derive(Debug)]
struct StagedBeforeStatus<'repository> {
	repository: &'repository Repository,
	staged: OnceLock<()>,
}

impl Capture for MovedAfterStatus<'_> {
	fn run(&self, call: &Call) -> io::Result<Captured> {
		let captured = self.repository.capture().run(call);
		let moves = runs(call, "status")
			&& self
				.remaining
				.try_update(Ordering::SeqCst, Ordering::SeqCst, |count| {
					count.checked_sub(1)
				})
				.is_ok();
		if moves {
			self.repository.run(self.command);
		}
		captured
	}
}

impl Capture for StagedBeforeStatus<'_> {
	fn run(&self, call: &Call) -> io::Result<Captured> {
		if runs(call, "status") {
			let () = *self.staged.wait();
		}
		let captured = self.repository.capture().run(call);
		if runs(call, "ls-files") {
			let () = *self
				.staged
				.get_or_init(|| self.repository.run(&["add", "--all"]));
		}
		captured
	}
}

fn runs(call: &Call, command: &str) -> bool {
	call.argv().iter().any(|argument| *argument == command)
}

fn tree_seen_by(capture: &dyn Capture, repository: &Repository) -> Result<Tree, GitError> {
	Git::discover(capture, repository.root())?.map_or_else(
		|| Ok(Tree::default()),
		|git| git.worktree_tree().map(|listing| listing.tree),
	)
}

fn tree_when_moved(
	repository: &Repository,
	command: &'static [&'static str],
	count: usize,
) -> Result<Tree, GitError> {
	let capture = MovedAfterStatus {
		command,
		remaining: AtomicUsize::new(count),
		repository,
	};
	tree_seen_by(&capture, repository)
}

fn with_2_commits() -> Repository {
	let repository = Repository::new();
	repository.write("file", "1");
	repository.commit("one");
	repository.write("file", "2");
	repository.commit("two");
	repository
}

#[test]
fn file_staged_before_status_has_its_present_content() {
	let repository = with_2_commits();
	repository.write("file", "changed");
	let capture = StagedBeforeStatus {
		repository: &repository,
		staged: OnceLock::new(),
	};
	assert_eq!(
		tree_seen_by(&capture, &repository).unwrap(),
		tree_of(&[("file", file("changed"))])
	);
}

#[test]
fn index_reset_or_emptied_after_status_leaves_the_present_content() {
	for command in [
		["reset", "--quiet", "HEAD~1"].as_slice(),
		["rm", "--quiet", "--cached", "file"].as_slice(),
	] {
		let repository = with_2_commits();
		assert_eq!(
			tree_when_moved(&repository, command, 1).unwrap(),
			tree_of(&[("file", file("2"))]),
			"{command:?}"
		);
	}
}

#[test]
fn index_that_never_rests_is_an_error() {
	let repository = with_2_commits();
	let error = tree_when_moved(&repository, &["read-tree", "HEAD"], usize::MAX).unwrap_err();
	assert!(
		error
			.to_string()
			.ends_with("the index changed during each of 10 attempts"),
		"{error}"
	);
}
