use std::path::Path;

use crate::other_worktree::worktree_list;

#[test]
fn every_checkout_is_listed_and_a_bare_repository_is_not() {
	let text = b"worktree /work/bare\nbare\n\n\
		worktree /work/a b\nHEAD 1111\nbranch refs/heads/main\n\n\
		worktree /work/side\nHEAD 2222\ndetached\nlocked\n";

	assert_eq!(
		worktree_list(text),
		[Path::new("/work/a b"), Path::new("/work/side")]
	);
	assert_eq!(worktree_list(b""), [""; 0].map(Path::new));
}
