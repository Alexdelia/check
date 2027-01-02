use std::ffi::OsString;
use std::io;
use std::os::fd::AsFd as _;
use std::os::unix::ffi::OsStrExt as _;

use listener::Listener;
use proc::LaunchStep;
use rustix::net::connect;
use rustix::thread::no_new_privs;
use ui::{Prose, prose};

use crate::file_limit::lower_to;
use crate::filtered::filtered;
use crate::guard::leave_guard;
use crate::letter_box::LetterBox;
use crate::message::{Hello, Message};
use crate::order::Order;
use crate::told::Told;
use crate::witness::leave_witness;

#[derive(Debug, Default)]
pub struct WatchStep {
	letter_box: Option<LetterBox>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Start {
	Allowed,
	WithoutAnybody,
}

impl LaunchStep for WatchStep {
	fn before_command(&mut self, word_list: &[OsString]) -> Result<(), Prose> {
		let told = Told::read(word_list);
		if let Some(limit) = told.file_limit {
			lower_to(limit);
		}
		let Some(order) = told.order else {
			return Ok(());
		};
		self.letter_box = visited(&order).ok();
		match &self.letter_box {
			Some(known) if watched(known, &order) == Start::WithoutAnybody => Err(prose!(
				"not started, the `check` that asked for this command has ended"
			)),
			_ => Ok(()),
		}
	}

	fn command_not_started(&mut self, error: &io::Error) {
		let number = error.raw_os_error().unwrap_or_default();
		if let Some(known) = &self.letter_box {
			drop(known.send(Message::NotStarted(number)));
		}
	}
}

fn handed_over(letter_box: &LetterBox, listener: &Listener) -> Start {
	loop {
		let sent = letter_box.hand_over(listener.as_fd(), listener.holds_calls());
		let answer = sent
			.and_then(|()| letter_box.read())
			.ok()
			.flatten()
			.map(|letter| letter.message);
		match answer {
			Some(Message::Again) => {}
			Some(Message::Thanks) => return Start::Allowed,
			_ => return Start::WithoutAnybody,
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

fn watched(letter_box: &LetterBox, order: &Order<'_>) -> Start {
	let answer = letter_box
		.read()
		.ok()
		.flatten()
		.map(|letter| letter.message);
	let Some(Message::Go(needs_guard)) = answer else {
		return Start::Allowed;
	};
	if needs_guard {
		let _: Option<()> = leave_guard(order.folder).ok();
	}
	match filtered(order.is_marked) {
		Ok(listener) => {
			let start = handed_over(letter_box, &listener);
			if start == Start::Allowed {
				let _: Option<()> = leave_witness(letter_box).ok();
			}
			start
		}
		Err(error) => {
			let number = error.raw_os_error().unwrap_or_default();
			let _: Option<()> = letter_box.send(Message::NotInstalled(number)).ok();
			Start::Allowed
		}
	}
}
