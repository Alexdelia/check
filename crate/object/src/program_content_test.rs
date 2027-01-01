use std::io::{Seek as _, Write as _};

use crate::test_support::{SectionDraft, sample_program};
use crate::{linked_program, program_content};

const NOTE: &[u8] = b"only for a debugger";

fn read(content: &[u8]) -> Vec<u8> {
	let mut file = tempfile::tempfile().unwrap();
	file.write_all(content).unwrap();
	file.rewind().unwrap();
	program_content(&file).unwrap()
}

#[test]
fn what_no_answer_needs_is_not_read() {
	let mut draft = sample_program();
	draft.section_list.push(SectionDraft {
		content: NOTE.to_vec(),
		kind: 1,
		name: ".debug_info",
		..SectionDraft::default()
	});
	let whole = draft.bytes();
	let partial = read(&whole);

	assert!(whole.windows(NOTE.len()).any(|part| part == NOTE));
	assert!(!partial.windows(NOTE.len()).any(|part| part == NOTE));
	assert_eq!(linked_program(&partial), linked_program(&whole));
}

#[test]
fn other_content_is_read_whole() {
	for content in [&b""[..], b"\x7fELF", &[7; 100]] {
		assert_eq!(read(content), content);
	}
}
