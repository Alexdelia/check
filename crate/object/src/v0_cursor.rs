#[derive(Clone, Copy)]
pub(crate) struct V0Cursor<'name> {
	pub at: usize,
	pub name: &'name [u8],
}

impl<'name> V0Cursor<'name> {
	pub(crate) fn base_62(&mut self) -> Option<usize> {
		let mut number = 0_usize;
		let mut is_first = true;
		loop {
			let digit = match self.next()? {
				b'_' if is_first => return Some(0),
				b'_' => return number.checked_add(1),
				byte @ b'0'..=b'9' => byte.checked_sub(b'0')?,
				byte @ b'a'..=b'z' => byte.checked_sub(b'a')?.checked_add(10)?,
				byte @ b'A'..=b'Z' => byte.checked_sub(b'A')?.checked_add(36)?,
				_ => return None,
			};
			is_first = false;
			number = number.checked_mul(62)?.checked_add(usize::from(digit))?;
		}
	}

	pub(crate) fn disambiguator(&mut self) -> Option<()> {
		if self.eat(b's') {
			let _: usize = self.base_62()?;
		}
		Some(())
	}

	pub(crate) fn eat(&mut self, letter: u8) -> bool {
		let is_next = self.name.get(self.at) == Some(&letter);
		if is_next {
			self.at = self.at.saturating_add(1);
		}
		is_next
	}

	pub(crate) fn identifier(&mut self) -> Option<&'name str> {
		self.disambiguator()?;
		let _: bool = self.eat(b'u');
		let start = self.at;
		while self.name.get(self.at).is_some_and(u8::is_ascii_digit) {
			self.at = self.at.checked_add(1)?;
		}
		let size: usize = str::from_utf8(self.name.get(start..self.at)?)
			.ok()?
			.parse()
			.ok()?;
		let _: bool = self.eat(b'_');
		let first = self.at;
		self.at = first.checked_add(size)?;
		str::from_utf8(self.name.get(first..self.at)?).ok()
	}

	pub(crate) fn next(&mut self) -> Option<u8> {
		let found = self.name.get(self.at).copied();
		self.at = self.at.saturating_add(1);
		found
	}
}
