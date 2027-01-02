use tree::Stamp;

#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(crate) struct SocketKey(Vec<u8>);

impl SocketKey {
	pub(crate) fn into_bytes(self) -> Vec<u8> {
		self.0
	}

	pub(crate) const fn of_bytes(byte_list: Vec<u8>) -> Self {
		Self(byte_list)
	}

	pub(crate) fn of_file(stamp: &Stamp) -> Self {
		let [_, _, device, inode, _, second, nanosecond, _] = stamp.number_list();
		Self(format!("{device}:{inode}:{second}:{nanosecond}").into_bytes())
	}

	pub(crate) fn of_number(number: u64) -> Self {
		Self(number.to_string().into_bytes())
	}
}
