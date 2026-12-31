use std::io::{self, ErrorKind};
use std::os::fd::{AsFd, BorrowedFd, OwnedFd};
use std::path::Path;
use std::sync::{Mutex, PoisonError};

use listener::Listener;
use rustix::net::sockopt::socket_peercred;
use rustix::net::{SocketFlags, accept_with, bind, listen};
use rustix::process::Pid;

use crate::letter_box::{Letter, LetterBox};
use crate::message::{Hello, Message};
use crate::reason::Reason;

const LONGEST_QUEUE: i32 = 4096;

#[derive(Debug)]
pub struct Guest {
	letter_box: LetterBox,
	seat: Option<OwnedFd>,
}

#[derive(Debug)]
pub struct Meeting {
	letter_box: LetterBox,
	spare: Mutex<Option<OwnedFd>>,
}

#[derive(Debug)]
pub enum News {
	NotArrived,
	NotInstalled(Reason),
	NotStarted(io::Error),
	Started,
	Watched(Listener),
}

impl Guest {
	pub fn ask_again(&self) -> io::Result<()> {
		self.letter_box.send(Message::Again)
	}

	pub fn hello(&self) -> io::Result<Hello> {
		match self.letter_box.read()?.map(|letter| letter.message) {
			Some(Message::Hello(hello)) => Ok(hello),
			_ => Err(ErrorKind::InvalidData.into()),
		}
	}

	pub fn let_in(&self) -> io::Result<()> {
		self.letter_box.send(Message::Go)
	}

	pub fn news(&mut self) -> News {
		drop(self.seat.take());
		let news = self
			.letter_box
			.read()
			.ok()
			.flatten()
			.map_or(News::Started, News::of);
		if matches!(news, News::Watched(_)) {
			let _: Option<()> = self.letter_box.send(Message::Thanks).ok();
		}
		news
	}

	pub fn process(&self) -> io::Result<Pid> {
		Ok(socket_peercred(&self.letter_box.0)?.pid)
	}

	pub fn reserve(&mut self) -> io::Result<()> {
		self.seat = Some(self.letter_box.0.try_clone()?);
		Ok(())
	}

	pub fn say_that_the_command_has_ended(&self) -> io::Result<()> {
		self.letter_box.send(Message::Ended)
	}

	pub fn send_away(&self) -> io::Result<()> {
		self.letter_box.send(Message::Stay)
	}
}

impl AsFd for Guest {
	fn as_fd(&self) -> BorrowedFd<'_> {
		self.letter_box.0.as_fd()
	}
}

impl Meeting {
	fn accepted(&self) -> io::Result<OwnedFd> {
		Ok(accept_with(&self.letter_box.0, SocketFlags::CLOEXEC)?)
	}

	pub fn guest(&self) -> io::Result<Guest> {
		Ok(Guest {
			letter_box: LetterBox(self.accepted()?),
			seat: None,
		})
	}

	pub fn open(folder: &Path) -> io::Result<Self> {
		let letter_box = LetterBox::with_address(folder, |socket, address| {
			bind(socket, address)?;
			listen(socket, LONGEST_QUEUE)
		})?;
		let spare = letter_box.0.try_clone()?;
		Ok(Self {
			letter_box,
			spare: Mutex::new(Some(spare)),
		})
	}

	pub fn turn_away(&self) -> io::Result<()> {
		let mut spare = self.spare.lock().unwrap_or_else(PoisonError::into_inner);
		drop(spare.take());
		let turned_away = self.accepted().map(drop);
		*spare = self.letter_box.0.try_clone().ok();
		turned_away
	}
}

impl AsFd for Meeting {
	fn as_fd(&self) -> BorrowedFd<'_> {
		self.letter_box.0.as_fd()
	}
}

impl News {
	fn of(letter: Letter) -> Self {
		match (letter.message, letter.descriptor) {
			(Message::Installed { holds_calls }, descriptor) => descriptor
				.map_or(Self::NotArrived, |known| {
					Self::Watched(Listener::handed_over(known, holds_calls))
				}),
			(Message::NotInstalled(number), _) => Self::NotInstalled(Reason::of_number(number)),
			(Message::NotStarted(number), _) => {
				Self::NotStarted(io::Error::from_raw_os_error(number))
			}
			(
				Message::Again
				| Message::Ended
				| Message::Go
				| Message::Hello(_)
				| Message::Stay
				| Message::Thanks,
				_,
			) => Self::Started,
		}
	}
}
