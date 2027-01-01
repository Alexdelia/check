use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use crate::byte_text::ByteText;
use crate::change::{Change, Manner, NewContent};
use crate::damage::damage_list;
use crate::surroundings::Surroundings;
use crate::tree_state::{FileKind, FileState, TreeState};

fn state(content: &str, mode: u32, time: i128) -> FileState {
	FileState {
		content: content.into(),
		inode: 1,
		kind: FileKind::File,
		mode,
		time,
	}
}

fn surroundings(file_list: &[(&str, FileState)]) -> Surroundings {
	Surroundings {
		tree: TreeState {
			file_map: file_list
				.iter()
				.map(|(path, known)| (PathBuf::from(path), known.clone()))
				.collect::<BTreeMap<_, _>>(),
			..TreeState::default()
		},
		..Surroundings::default()
	}
}

fn write(path: &str, content: &str) -> Change {
	Change::Write(NewContent {
		content: ByteText(content.into()),
		is_executable: Some(false),
		manner: Manner::InPlace,
		path: ByteText::of_path(Path::new(path)),
	})
}

#[test]
fn an_edit_during_the_run_has_to_stand_as_it_was_written() {
	let before = surroundings(&[("a", state("old", 0o644, 1)), ("b", state("b", 0o644, 1))]);
	let expected = before.after_edit(&[write("a", "new")]);
	let damage = |found: &FileState| {
		damage_list(
			&expected,
			&surroundings(&[("a", found.clone()), ("b", state("b", 0o644, 1))]),
		)
	};
	assert_eq!(damage(&state("new", 0o644, 7)), Vec::<String>::new());
	assert_eq!(damage(&state("old", 0o644, 1)), ["a: content"]);
	assert_eq!(damage(&state("new", 0o600, 7)), ["a: mode"]);
	let other = surroundings(&[("a", state("new", 0o644, 7)), ("b", state("b", 0o644, 2))]);
	assert_eq!(damage_list(&expected, &other), ["b: time"]);
}

#[test]
fn a_file_the_edit_took_away_must_not_come_back() {
	let before = surroundings(&[("a", state("old", 0o644, 1))]);
	let gone = Change::Remove(ByteText::of_path(Path::new("a")));
	let expected = before.clone().after_edit(&[gone]);
	assert_eq!(damage_list(&expected, &before), ["a: new file"]);
	assert_eq!(
		damage_list(&expected, &surroundings(&[])),
		Vec::<String>::new()
	);
}
