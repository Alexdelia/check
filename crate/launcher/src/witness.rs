use std::io;
use std::os::fd::AsFd as _;

use listener::{leave_behind, mark_the_end};
use rustix::process::setpgid;

use crate::letter_box::LetterBox;
use crate::message::Message;

pub(crate) fn leave_witness(letter_box: &LetterBox) -> io::Result<()> {
	leave_behind(letter_box.0.as_fd(), || testify(letter_box))
}

fn has_more_to_wait_for(letter_box: &LetterBox) -> bool {
	matches!(letter_box.read(), Ok(Some(letter)) if letter.message != Message::Ended)
}

fn testify(letter_box: &LetterBox) {
	let _: Option<()> = setpgid(None, None).ok();
	while has_more_to_wait_for(letter_box) {}
	mark_the_end();
}
