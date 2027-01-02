use std::collections::BTreeSet;
use std::path::PathBuf;

use crate::{FileState, LineEnding, MessageCleanup, MessageForm};

fn changed(change: impl FnOnce(&mut FileState)) -> FileState {
	let mut state = FileState::default();
	change(&mut state);
	state
}

fn of_message(change: impl FnOnce(&mut MessageForm)) -> FileState {
	changed(|state| change(&mut state.message))
}

#[test]
fn every_part_of_a_state_changes_its_digest() {
	let state_list = [
		changed(|state| state.ending = Some(LineEnding::Newline)),
		changed(|state| state.ending = Some(LineEnding::CarriageReturnNewline)),
		changed(|state| state.disk_content = Some("a".to_owned())),
		changed(|state| state.is_executable = true),
		changed(|state| state.lost_target = Some(PathBuf::from("a"))),
		changed(|state| state.twin = Some(PathBuf::from("a"))),
		changed(|state| state.was_link = true),
		of_message(|form| form.cleanup = MessageCleanup::Space),
		of_message(|form| form.comment = b";".to_vec()),
		of_message(|form| form.is_edited = false),
	];
	assert_eq!(FileState::default().digest(), None);
	let digest_set: BTreeSet<Vec<u8>> = state_list.iter().filter_map(FileState::digest).collect();
	assert_eq!(digest_set.len(), state_list.len());
}
