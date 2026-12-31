use std::ffi::OsString;
use std::io;
use std::os::fd::AsFd as _;
use std::os::unix::ffi::OsStrExt as _;
use std::path::Path;

use capture::replaced_by;
use listener::Listener;
use rustix::net::connect;
use rustix::process::{Pid, ioctl_tiocsctty, setsid};
use rustix::stdio::stdin;
use rustix::thread::no_new_privs;

use crate::filtered::filtered;
use crate::letter_box::LetterBox;
use crate::message::{Hello, Message};
use crate::order::Order;
use crate::witness::leave_witness;

#[derive(Debug)]
pub struct NotStarted {
	pub error: io::Error,
	pub is_told: bool,
}

#[must_use]
pub fn launch(argument_list: &[OsString]) -> Option<NotStarted> {
	let (order, call) = Order::read(argument_list)?;
	let letter_box = order
		.folder
		.and_then(|folder| visited(folder, order.unit).ok());
	let error = match own_session(order.takes_terminal) {
		Ok(()) => {
			if let Some(known) = &letter_box {
				drop(watched(known));
			}
			replaced_by(&call)
		}
		Err(error) => error,
	};
	let number = error.raw_os_error().unwrap_or_default();
	let is_told = letter_box.is_some_and(|known| known.send(Message::NotStarted(number)).is_ok());
	Some(NotStarted { error, is_told })
}

fn handed_over(letter_box: &LetterBox, listener: &Listener) -> io::Result<()> {
	loop {
		letter_box.hand_over(listener.as_fd())?;
		let answer = letter_box.read()?.map(|letter| letter.message);
		if answer != Some(Message::Again) {
			return Ok(());
		}
	}
}

fn own_session(takes_terminal: bool) -> io::Result<()> {
	let _: Pid = setsid()?;
	if takes_terminal {
		ioctl_tiocsctty(stdin())?;
	}
	Ok(())
}

fn visited(folder: &Path, unit: u64) -> io::Result<LetterBox> {
	let letter_box = LetterBox::with_address(folder, |socket, address| connect(socket, address))?;
	let sample = folder.as_os_str().as_bytes().as_ptr().addr();
	letter_box.send(Message::Hello(Hello {
		is_restricted: no_new_privs()?,
		sample: u64::try_from(sample).map_err(io::Error::other)?,
		unit,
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
