use std::fs::{self, File};
use std::os::fd::AsFd as _;
use std::path::{Path, PathBuf};
use std::thread;

use rustix::event::{PollFd, PollFlags, poll};
use rustix::net::connect;
use rustix::process::getpid;
use tempfile::TempDir;

use crate::letter_box::LetterBox;
use crate::meeting::{Guest, Meeting, News, Visitor};
use crate::message::{Hello, Message};
use crate::reason::Reason;

const HELLO: Hello = Hello {
	is_restricted: false,
	sample: 1,
	unit: 7,
};

fn met(folder: &Path) -> (LetterBox, Guest) {
	let meeting = Meeting::open(folder).unwrap();
	let visitor =
		LetterBox::with_address(folder, |socket, address| connect(socket, address)).unwrap();
	visitor.send(Message::Hello(HELLO)).unwrap();
	let mut waited = [PollFd::new(&meeting, PollFlags::IN)];
	assert_eq!(poll(&mut waited, None), Ok(1));
	let guest = meeting.guest().unwrap();
	assert_eq!(guest.visitor().unwrap(), Visitor::Command(HELLO));
	assert_eq!(guest.process().unwrap(), getpid());
	(visitor, guest)
}

fn news_of(message: Message) -> News {
	let folder = TempDir::new().unwrap();
	let (visitor, mut guest) = met(folder.path());
	guest.reserve().unwrap();
	guest.let_in(true).unwrap();
	assert_eq!(visitor.read().unwrap().unwrap().message, Message::Go(true));
	visitor.send(message).unwrap();
	guest.news()
}

#[test]
fn guest_is_let_in_and_tells_what_became_of_it() {
	assert!(matches!(
		news_of(Message::NotInstalled(16)),
		News::NotInstalled(Reason::AlreadyTraced)
	));
	assert!(matches!(
		news_of(Message::Installed { holds_calls: true }),
		News::NotArrived
	));
	assert!(matches!(
		news_of(Message::NotStarted(2)),
		News::NotStarted(error) if error.raw_os_error() == Some(2_i32)
	));
}

#[test]
fn listener_arrives_as_a_descriptor() {
	let folder = TempDir::new().unwrap();
	let (visitor, mut guest) = met(folder.path());
	let handed = File::open(folder.path()).unwrap();
	visitor.hand_over(handed.as_fd(), true).unwrap();
	assert!(matches!(
		guest.news(),
		News::Watched(listener) if listener.holds_calls()
	));
	guest.thank().unwrap();
	assert_eq!(visitor.read().unwrap().unwrap().message, Message::Thanks);
	drop(visitor);
	assert!(matches!(guest.news(), News::Started));
}

#[test]
fn guest_that_is_sent_away_is_told_so() {
	let folder = TempDir::new().unwrap();
	let (visitor, guest) = met(folder.path());
	guest.send_away().unwrap();
	assert_eq!(visitor.read().unwrap().unwrap().message, Message::Stay);
	drop(guest);
	assert!(visitor.read().unwrap().is_none());
}

#[test]
fn folder_of_the_meeting_may_have_a_very_long_name() {
	let folder = TempDir::new().unwrap();
	let long: PathBuf = folder.path().join("a".repeat(200)).join("b".repeat(200));
	fs::create_dir_all(&long).unwrap();
	let waiting = long.clone();
	thread::spawn(move || drop(met(&waiting))).join().unwrap();
	assert!(long.join("meeting").exists());
}

#[test]
fn guest_whose_listener_got_lost_is_asked_again() {
	let folder = TempDir::new().unwrap();
	let (visitor, guest) = met(folder.path());
	guest.ask_again().unwrap();
	assert_eq!(visitor.read().unwrap().unwrap().message, Message::Again);
}

#[test]
fn guest_that_is_turned_away_waits_for_nothing() {
	let folder = TempDir::new().unwrap();
	let meeting = Meeting::open(folder.path()).unwrap();
	for _ in ["first", "second"] {
		let visitor =
			LetterBox::with_address(folder.path(), |socket, address| connect(socket, address))
				.unwrap();
		meeting.turn_away().unwrap();
		assert!(visitor.read().unwrap().is_none());
	}
}
