#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Answer {
	Invalid,
	Missing,
	NotFolder,
	Present,
	Refused,
	Silent,
	TooLong,
}

impl Answer {
	pub(crate) const fn of_error(name: &[u8]) -> Self {
		match name {
			b"EINVAL" => Self::Invalid,
			b"ENAMETOOLONG" => Self::TooLong,
			b"ENOENT" => Self::Missing,
			b"ENOTDIR" => Self::NotFolder,
			b"EBUSY" | b"EEXIST" | b"EISDIR" | b"ELOOP" | b"ENOEXEC" | b"ENOTEMPTY" | b"ENXIO"
			| b"ETXTBSY" => Self::Present,
			b"EAGAIN" | b"EBADF" | b"EFAULT" | b"EINTR" | b"EMFILE" | b"ENFILE" | b"ENOMEM"
			| b"ENOSYS" => Self::Silent,
			_ => Self::Refused,
		}
	}
}
