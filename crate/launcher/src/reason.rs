use std::error::Error;
use std::fmt::{self, Display, Formatter};
use std::io::{self, ErrorKind};

const BUSY: i32 = 16;
const INVALID: i32 = 22;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Reason {
	AlreadyTraced,
	Forbidden,
	Gone,
	Kernel,
	Memory,
	NoProcessFolder,
	Processor,
	PtraceScope(u32),
	System(i32),
}

impl Reason {
	pub(crate) fn of_error(error: &io::Error) -> Self {
		error.raw_os_error().map_or(Self::Gone, Self::of_number)
	}

	pub(crate) fn of_number(number: i32) -> Self {
		let error = io::Error::from_raw_os_error(number);
		match (number, error.kind()) {
			(BUSY, _) => Self::AlreadyTraced,
			(INVALID, _) => Self::Kernel,
			(_, ErrorKind::PermissionDenied | ErrorKind::Unsupported) => Self::Forbidden,
			_ => Self::System(number),
		}
	}
}

impl Error for Reason {}

impl Display for Reason {
	fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
		match self {
			Self::AlreadyTraced => f.write_str("another tracer already watches this process"),
			Self::Forbidden => {
				f.write_str("the container forbids it, allow the system call `seccomp`")
			}
			Self::Gone => f.write_str("the command ended before it could be watched"),
			Self::Kernel => f.write_str("the kernel is too old, 5.9 or later is needed"),
			Self::Memory => f.write_str("the memory of the command cannot be read"),
			Self::NoProcessFolder => f.write_str("`/proc` does not show this process, mount it"),
			Self::Processor => f.write_str("only x86_64 and aarch64 can be watched"),
			Self::PtraceScope(scope) => {
				write!(f, "`kernel.yama.ptrace_scope` is {scope}, set it to 1")
			}
			Self::System(number) => {
				let error = io::Error::from_raw_os_error(*number);
				write!(f, "the system refused: {error}")
			}
		}
	}
}
