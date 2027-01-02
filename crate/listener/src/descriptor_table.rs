use std::io;

use libc::{SYS_kcmp, c_long, syscall};

use crate::listener::done;

const KCMP_FILES: c_long = 2;

pub fn share_descriptors(one: u32, other: u32) -> io::Result<bool> {
	// https://man7.org/linux/man-pages/man2/kcmp.2.html#safety:
	let order = unsafe {
		syscall(
			SYS_kcmp,
			c_long::from(one),
			c_long::from(other),
			KCMP_FILES,
			0,
			0,
		)
	};
	done(order).map(|known| known == 0)
}
