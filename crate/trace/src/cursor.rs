use std::borrow::Cow;

const LONGEST_OCTAL: usize = 3;
const OCTAL_RADIX: u8 = 8;

#[derive(Clone, Copy, Debug)]
pub(crate) struct Cursor<'line> {
	rest: &'line [u8],
}

impl<'line> Cursor<'line> {
	fn advance(&mut self, count: usize) {
		self.rest = self.rest.get(count..).unwrap_or_default();
	}

	fn balanced(&mut self) -> Option<()> {
		let mut depth = 0_usize;
		loop {
			match self.byte()? {
				b'"' => {
					self.advance(1);
					drop(self.escaped(b'"')?);
					continue;
				}
				b'<' if self.rest.starts_with(b"</") => {
					self.advance(1);
					drop(self.escaped(b'>')?);
					continue;
				}
				b'(' | b'[' | b'{' => depth = depth.saturating_add(1),
				b')' | b',' if depth == 0 => return Some(()),
				b')' | b']' | b'}' => depth = depth.saturating_sub(1),
				_ => {}
			}
			self.advance(1);
		}
	}

	pub(crate) const fn byte(&self) -> Option<u8> {
		if let [first, ..] = *self.rest {
			Some(first)
		} else {
			None
		}
	}

	fn escape(&mut self) -> Option<u8> {
		match self.next_byte()? {
			b'f' => Some(0x0C),
			b'n' => Some(b'\n'),
			b'r' => Some(b'\r'),
			b't' => Some(b'\t'),
			b'v' => Some(0x0B),
			digit @ b'0'..=b'7' => Some(self.octal(digit)),
			other => Some(other),
		}
	}

	pub(crate) fn escaped(&mut self, end: u8) -> Option<Cow<'line, [u8]>> {
		let plain = self.take_while(|byte| byte != end && byte != b'\\');
		if self.take(&[end]) {
			return Some(Cow::Borrowed(plain));
		}
		let mut text = plain.to_vec();
		loop {
			match self.next_byte()? {
				byte if byte == end => return Some(Cow::Owned(text)),
				b'\\' => text.push(self.escape()?),
				byte => text.push(byte),
			}
		}
	}

	pub(crate) const fn new(line: &'line [u8]) -> Self {
		Self { rest: line }
	}

	fn next_byte(&mut self) -> Option<u8> {
		let byte = self.byte()?;
		self.advance(1);
		Some(byte)
	}

	pub(crate) fn number(&mut self) -> Option<u32> {
		str::from_utf8(self.take_while(|byte| byte.is_ascii_digit()))
			.ok()?
			.parse()
			.ok()
	}

	fn octal(&mut self, first: u8) -> u8 {
		let mut value = first.wrapping_sub(b'0');
		for _ in 1..LONGEST_OCTAL {
			let Some(digit @ b'0'..=b'7') = self.byte() else {
				break;
			};
			value = value
				.wrapping_mul(OCTAL_RADIX)
				.wrapping_add(digit.wrapping_sub(b'0'));
			self.advance(1);
		}
		value
	}

	pub(crate) fn other_argument(&mut self) -> Option<&'line [u8]> {
		let start = self.rest;
		self.balanced()?;
		start.get(..start.len().saturating_sub(self.rest.len()))
	}

	pub(crate) const fn rest(&self) -> &'line [u8] {
		self.rest
	}

	pub(crate) fn skip_space(&mut self) {
		let _: &[u8] = self.take_while(|byte| byte == b' ');
	}

	pub(crate) fn take(&mut self, literal: &[u8]) -> bool {
		let rest = self.rest.strip_prefix(literal);
		self.rest = rest.unwrap_or(self.rest);
		rest.is_some()
	}

	pub(crate) fn take_while<Accept>(&mut self, accepts: Accept) -> &'line [u8]
	where
		Accept: Fn(u8) -> bool,
	{
		let length = self
			.rest
			.iter()
			.position(|byte| !accepts(*byte))
			.unwrap_or(self.rest.len());
		let (taken, rest) = self.rest.split_at_checked(length).unwrap_or_default();
		self.rest = rest;
		taken
	}

	pub(crate) fn word(&mut self) -> &'line [u8] {
		self.take_while(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
	}
}
