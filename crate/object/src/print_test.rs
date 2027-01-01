use crate::{Hole, Print};

const CONTENT: [u8; 8] = [1, 2, 3, 4, 5, 6, 7, 8];

#[test]
fn bytes_the_linker_writes_do_not_count_and_every_other_one_does() {
	let print = Print::new(&CONTENT, vec![Hole { end: 6, start: 2 }], 8);

	for at in 0..CONTENT.len() {
		let mut changed = CONTENT;
		changed[at] = 99;
		assert_eq!(print.is_at(&changed), (2..6).contains(&at), "byte {at}");
	}
	assert!(print.is_at(&[&CONTENT[..], &[9]].concat()));
	assert!(!print.is_at(&CONTENT[..7]));
}

#[test]
fn hole_behind_the_content_is_harmless() {
	let print = Print::new(&CONTENT, vec![Hole { end: 90, start: 80 }], 8);

	assert!(print.is_at(&CONTENT));
}
