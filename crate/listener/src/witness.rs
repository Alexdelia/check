use std::io;
use std::os::fd::{AsRawFd as _, BorrowedFd};

use libc::{
	CLONE_PARENT, SIGCHLD, SYS_clone, SYS_close_range, SYS_seccomp, c_int, c_long, c_uint, syscall,
};

use crate::filter::MARK;
use crate::listener::done;

const HIGHEST: c_uint = c_uint::MAX;
const MOST_DESCRIPTORS: c_int = 4096;
const NOTHING: c_long = 0;

pub fn leave_behind<Act>(kept: BorrowedFd<'_>, act: Act) -> io::Result<()>
where
	Act: FnOnce(),
{
	let flags = c_long::from(CLONE_PARENT | SIGCHLD);
	// https://man7.org/linux/man-pages/man2/clone.2.html#safety:
	let code = unsafe { syscall(SYS_clone, flags, NOTHING, NOTHING, NOTHING, NOTHING) };
	if done(code)? != 0 {
		return Ok(());
	}
	close_all_but(kept.as_raw_fd());
	act();
	// https://man7.org/linux/man-pages/man2/exit_group.2.html#safety:
	unsafe { libc::_exit(0) }
}

pub fn mark_the_end() {
	// https://man7.org/linux/man-pages/man2/seccomp.2.html#safety:
	let _: c_long = unsafe { syscall(SYS_seccomp, c_long::from(MARK), NOTHING, NOTHING) };
}

fn close_all_but(kept: c_int) {
	let own = kept.cast_unsigned();
	let below = own
		.checked_sub(1)
		.map_or(Ok(()), |last| close_range(0, last));
	if below.is_ok() && close_range(own.saturating_add(1), HIGHEST).is_ok() {
		return;
	}
	for descriptor in (0_i32..MOST_DESCRIPTORS).filter(|one| *one != kept) {
		// https://man7.org/linux/man-pages/man2/close.2.html#safety:
		let _: c_int = unsafe { libc::close(descriptor) };
	}
}

fn close_range(first: c_uint, last: c_uint) -> io::Result<()> {
	// https://man7.org/linux/man-pages/man2/close_range.2.html#safety:
	let code = unsafe {
		syscall(
			SYS_close_range,
			c_long::from(first),
			c_long::from(last),
			NOTHING,
		)
	};
	done(code).map(drop)
}
