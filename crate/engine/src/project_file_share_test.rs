use std::path::Path;
use std::sync::Arc;

use finding::{GuessRequest, ToolText, guess};
use tree::WorktreeListing;

use crate::project_file_share::ProjectFileShare;

const UNREAD: &str = "<uninit>";

#[test]
fn list_of_files_is_read_once_for_every_check() {
	let share = ProjectFileShare::default();
	let listing = Arc::new(WorktreeListing::default());
	let first = share.of(Arc::clone(&listing));
	let request = GuessRequest {
		folder: Path::new("/repo"),
		project_file: &first,
		root: Path::new("/repo"),
	};
	assert!(format!("{first:?}").contains(UNREAD));
	let output = ToolText::new(b"src/a.txt:3: error: odd\n".to_vec(), Vec::new());
	assert_eq!(guess(&output, request).finding_list, []);

	let second = share.of(Arc::clone(&listing));
	assert!(!format!("{second:?}").contains(UNREAD));
	let other = share.of(Arc::new(WorktreeListing::clone(&listing)));
	assert!(format!("{other:?}").contains(UNREAD));
}
