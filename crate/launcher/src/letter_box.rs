use std::io::{self, ErrorKind, IoSlice, IoSliceMut};
use std::mem::MaybeUninit;
use std::os::fd::{AsRawFd as _, BorrowedFd, OwnedFd};
use std::path::Path;

use rustix::cmsg_space;
use rustix::event::{Timespec, poll};
use rustix::fs::{CWD, Mode, OFlags, openat};
use rustix::io::Errno;
use rustix::net::{
	AddressFamily, RecvAncillaryBuffer, RecvAncillaryMessage, RecvFlags, SendAncillaryBuffer,
	SendAncillaryMessage, SendFlags, SocketAddrUnix, SocketFlags, SocketType, recvmsg, send,
	sendmsg, socket_with,
};

use crate::handing_over::HANDING_OVER;
use crate::message::Message;

const LONGEST_MESSAGE: usize = 32;
const MOST_TRIES: usize = 1000;
const NAME: &str = "meeting";
const PAUSE: Timespec = Timespec {
	tv_nsec: 10_000_000,
	tv_sec: 0,
};

#[derive(Debug)]
pub(crate) struct LetterBox(pub OwnedFd);

#[derive(Debug)]
pub(crate) struct Letter {
	pub descriptor: Option<OwnedFd>,
	pub message: Message,
}

impl LetterBox {
	pub(crate) fn hand_over(
		&self,
		descriptor: BorrowedFd<'_>,
		holds_calls: bool,
	) -> io::Result<()> {
		let descriptor_list = [descriptor];
		let mut space = [MaybeUninit::uninit(); cmsg_space!(ScmRights(1))];
		let mut control = SendAncillaryBuffer::new(&mut space);
		if !control.push(SendAncillaryMessage::ScmRights(&descriptor_list)) {
			return Err(ErrorKind::InvalidInput.into());
		}
		let text = Message::Installed { holds_calls }.text();
		for _ in 0..MOST_TRIES {
			match sendmsg(&self.0, &[IoSlice::new(&text)], &mut control, HANDING_OVER) {
				Err(Errno::TOOMANYREFS) => {
					let _: Option<usize> = poll(&mut [], Some(&PAUSE)).ok();
				}
				ended => return ended.map(drop).map_err(io::Error::from),
			}
		}
		Err(Errno::TOOMANYREFS.into())
	}

	pub(crate) fn read(&self) -> io::Result<Option<Letter>> {
		let mut text = [0; LONGEST_MESSAGE];
		let mut space = [MaybeUninit::uninit(); cmsg_space!(ScmRights(1))];
		let mut control = RecvAncillaryBuffer::new(&mut space);
		let received = recvmsg(
			&self.0,
			&mut [IoSliceMut::new(&mut text)],
			&mut control,
			RecvFlags::CMSG_CLOEXEC,
		)?;
		let descriptor = control.drain().find_map(|part| {
			if let RecvAncillaryMessage::ScmRights(mut descriptor_list) = part {
				descriptor_list.next()
			} else {
				None
			}
		});
		let whole = text.get(..received.bytes).unwrap_or_default();
		if whole.is_empty() {
			return Ok(None);
		}
		Message::of(whole)
			.map(|message| {
				Some(Letter {
					descriptor,
					message,
				})
			})
			.ok_or_else(|| ErrorKind::InvalidData.into())
	}

	pub(crate) fn send(&self, message: Message) -> io::Result<()> {
		let _: usize = send(&self.0, &message.text(), SendFlags::NOSIGNAL)?;
		Ok(())
	}

	pub(crate) fn with_address<Act>(folder: &Path, act: Act) -> io::Result<Self>
	where
		Act: FnOnce(&OwnedFd, &SocketAddrUnix) -> Result<(), Errno>,
	{
		let door = openat(
			CWD,
			folder,
			OFlags::PATH | OFlags::DIRECTORY | OFlags::CLOEXEC,
			Mode::empty(),
		)?;
		let short = format!("/proc/self/fd/{number}/{NAME}", number = door.as_raw_fd());
		let address = SocketAddrUnix::new(short)?;
		let socket = socket_with(
			AddressFamily::UNIX,
			SocketType::SEQPACKET,
			SocketFlags::CLOEXEC,
			None,
		)?;
		act(&socket, &address)?;
		Ok(Self(socket))
	}
}
