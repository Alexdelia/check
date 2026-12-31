use std::ffi::OsString;
use std::io;
use std::os::fd::AsFd as _;
use std::os::unix::ffi::OsStrExt as _;

use listener::Listener;
use proc::LaunchStep;
use rustix::net::connect;
use rustix::thread::no_new_privs;
use ui::Prose;

use crate::filtered::filtered;
use crate::letter_box::LetterBox;
use crate::message::{Hello, Message};
use crate::order::Order;
use crate::witness::leave_witness;

#[derive(Debug, Default)]
pub struct WatchStep {
	letter_box: Option<LetterBox>,
}

impl LaunchStep for WatchStep {
	fn before_command(&mut self, word_list: &[OsString]) -> Result<(), Prose> {
		self.letter_box = Order::read(word_list).and_then(|order| visited(&order).ok());
		if let Some(known) = &self.letter_box {
			drop(watched(known));
		}
		Ok(())
	}

	fn command_not_started(&mut self, error: &io::Error) {
		let number = error.raw_os_error().unwrap_or_default();
		if let Some(known) = &self.letter_box {
			drop(known.send(Message::NotStarted(number)));
		}
	}
}

fn handed_over(letter_box: &LetterBox, listener: &Listener) -> io::Result<()> {
	loop {
		letter_box.hand_over(listener.as_fd(), listener.holds_calls())?;
		let answer = letter_box.read()?.map(|letter| letter.message);
		if answer != Some(Message::Again) {
			return Ok(());
		}
	}
}

fn visited(order: &Order<'_>) -> io::Result<LetterBox> {
	let letter_box =
		LetterBox::with_address(order.folder, |socket, address| connect(socket, address))?;
	let sample = order.folder.as_os_str().as_bytes().as_ptr().addr();
	letter_box.send(Message::Hello(Hello {
		is_restricted: no_new_privs()?,
		sample: u64::try_from(sample).map_err(io::Error::other)?,
		unit: order.unit,
	}))?;
	Ok(letter_box)
}

fn watched(letter_box: &LetterBox) -> io::Result<()> {
	let is_let_in = letter_box
		.read()?
		.is_some_and(|letter| letter.message == Message::Go);
	if !is_let_in {
		return Ok(());
	}
	match filtered() {
		Ok(listener) => {
			handed_over(letter_box, &listener)?;
			leave_witness(letter_box)
		}
		Err(error) => letter_box.send(Message::NotInstalled(
			error.raw_os_error().unwrap_or_default(),
		)),
	}
}
