use std::io;
use std::os::fd::{AsFd, AsRawFd as _, BorrowedFd, FromRawFd as _, OwnedFd};

use libc::{
	ENOSYS, EROFS, SECCOMP_FILTER_FLAG_NEW_LISTENER, SECCOMP_FILTER_FLAG_SPEC_ALLOW,
	SECCOMP_FILTER_FLAG_WAIT_KILLABLE_RECV, SECCOMP_IOCTL_NOTIF_RECV, SECCOMP_IOCTL_NOTIF_SEND,
	SECCOMP_IOCTL_NOTIF_SET_FLAGS, SECCOMP_SET_MODE_FILTER, SYS_seccomp, c_int, c_long, c_ulong,
	ioctl, seccomp_data, seccomp_notif, seccomp_notif_resp, sock_fprog, syscall,
};

use crate::filter::{Machine, code};

const GO_ON: u32 = 1;
const PLAIN: c_ulong = SECCOMP_FILTER_FLAG_NEW_LISTENER | SECCOMP_FILTER_FLAG_SPEC_ALLOW;
const UNINTERRUPTED: c_ulong = PLAIN | SECCOMP_FILTER_FLAG_WAIT_KILLABLE_RECV;
const WAKE_ANYWHERE: u64 = 0;
const WAKE_ON_THE_SAME_PROCESSOR: u64 = 1;

#[derive(Debug)]
pub struct Listener {
	descriptor: OwnedFd,
	holds_calls: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Notification {
	pub architecture: u32,
	pub argument_list: [u64; 6],
	pub id: u64,
	pub number: u32,
	pub thread: u32,
}

impl Listener {
	fn answer(&self, id: u64, error: c_int, flags: u32) -> io::Result<()> {
		let mut answer = seccomp_notif_resp {
			error,
			flags,
			id,
			val: 0,
		};
		// https://man7.org/linux/man-pages/man2/seccomp_unotify.2.html#safety:
		let code = unsafe {
			ioctl(
				self.descriptor.as_raw_fd(),
				SECCOMP_IOCTL_NOTIF_SEND,
				&raw mut answer,
			)
		};
		done(c_long::from(code)).map(drop)
	}

	pub fn deny_writing(&self, id: u64) -> io::Result<()> {
		self.answer(id, EROFS.saturating_neg(), 0)
	}

	pub fn go_on(&self, id: u64) -> io::Result<()> {
		self.answer(id, 0, GO_ON)
	}

	#[must_use]
	pub const fn handed_over(descriptor: OwnedFd, holds_calls: bool) -> Self {
		Self {
			descriptor,
			holds_calls,
		}
	}

	#[must_use]
	pub const fn holds_calls(&self) -> bool {
		self.holds_calls
	}

	pub fn install(machine_list: &[Machine]) -> io::Result<Self> {
		let mut code = code(machine_list);
		let program = sock_fprog {
			filter: code.as_mut_ptr(),
			len: u16::try_from(code.len()).map_err(io::Error::other)?,
		};
		installed(&program, UNINTERRUPTED)
			.map(|descriptor| Self::handed_over(descriptor, true))
			.or_else(|_| {
				installed(&program, PLAIN).map(|descriptor| Self::handed_over(descriptor, false))
			})
	}

	pub fn receive(&self) -> io::Result<Notification> {
		let mut found = seccomp_notif {
			data: seccomp_data {
				arch: 0,
				args: [0; 6],
				instruction_pointer: 0,
				nr: 0,
			},
			flags: 0,
			id: 0,
			pid: 0,
		};
		// https://man7.org/linux/man-pages/man2/seccomp_unotify.2.html#safety:
		let code = unsafe {
			ioctl(
				self.descriptor.as_raw_fd(),
				SECCOMP_IOCTL_NOTIF_RECV,
				&raw mut found,
			)
		};
		done(c_long::from(code)).map(|_| Notification {
			architecture: found.data.arch,
			argument_list: found.data.args,
			id: found.id,
			number: found.data.nr.cast_unsigned(),
			thread: found.pid,
		})
	}

	pub fn refuse(&self, id: u64) -> io::Result<()> {
		self.answer(id, ENOSYS.saturating_neg(), 0)
	}

	pub fn wake_on_the_same_processor(&self, is_wanted: bool) -> io::Result<()> {
		// https://man7.org/linux/man-pages/man2/seccomp_unotify.2.html#safety:
		let code = unsafe {
			ioctl(
				self.descriptor.as_raw_fd(),
				SECCOMP_IOCTL_NOTIF_SET_FLAGS,
				if is_wanted {
					WAKE_ON_THE_SAME_PROCESSOR
				} else {
					WAKE_ANYWHERE
				},
			)
		};
		done(c_long::from(code)).map(drop)
	}
}

impl AsFd for Listener {
	fn as_fd(&self) -> BorrowedFd<'_> {
		self.descriptor.as_fd()
	}
}

pub(crate) fn done(code: c_long) -> io::Result<c_long> {
	if code < 0 {
		Err(io::Error::last_os_error())
	} else {
		Ok(code)
	}
}

fn installed(program: &sock_fprog, flags: c_ulong) -> io::Result<OwnedFd> {
	// https://man7.org/linux/man-pages/man2/seccomp.2.html#safety:
	let code = unsafe {
		syscall(
			SYS_seccomp,
			SECCOMP_SET_MODE_FILTER,
			flags,
			&raw const *program,
		)
	};
	let number = done(code).and_then(|raw| c_int::try_from(raw).map_err(io::Error::other))?;
	// https://doc.rust-lang.org/std/os/fd/trait.FromRawFd.html#safety:
	Ok(unsafe { OwnedFd::from_raw_fd(number) })
}
