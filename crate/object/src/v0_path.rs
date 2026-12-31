use crate::v0_cursor::V0Cursor;
use crate::v0_type::basic_type;

const DEEPEST: usize = 64;
const END: u8 = b'E';
const LONGEST: usize = 4096;
const MOST_STEP: usize = 4096;

struct V0Reader<'name> {
	cursor: V0Cursor<'name>,
	depth: usize,
	is_silent: bool,
	step: usize,
	text: String,
}

impl V0Reader<'_> {
	fn back(&mut self, read: fn(&mut Self) -> Option<()>) -> Option<()> {
		let start = self.cursor.at.checked_sub(1)?;
		let target = self.cursor.base_62()?;
		if target >= start {
			return None;
		}
		let after = self.cursor.at;
		self.cursor.at = target;
		read(self)?;
		self.cursor.at = after;
		Some(())
	}

	fn binder(&mut self) -> Option<()> {
		if self.cursor.eat(b'G') {
			let _: usize = self.cursor.base_62()?;
		}
		Some(())
	}

	fn bound_list(&mut self) -> Option<()> {
		self.binder()?;
		while !self.cursor.eat(END) {
			self.path()?;
			while self.cursor.eat(b'p') {
				let _: &str = self.cursor.identifier()?;
				self.silent(Self::kind)?;
			}
		}
		if self.cursor.eat(b'L') {
			let _: usize = self.cursor.base_62()?;
		}
		Some(())
	}

	fn constant(&mut self) -> Option<()> {
		self.nested(Self::constant_body)
	}

	fn constant_body(&mut self) -> Option<()> {
		if self.cursor.eat(b'B') {
			return self.back(Self::constant);
		}
		if self.cursor.next()? == b'p' {
			return Some(());
		}
		for _ in 0..LONGEST {
			if self.cursor.next()? == b'_' {
				return Some(());
			}
		}
		None
	}

	fn function(&mut self) -> Option<()> {
		self.binder()?;
		let _: bool = self.cursor.eat(b'U');
		if self.cursor.eat(b'K') && !self.cursor.eat(b'C') {
			let _: &str = self.cursor.identifier()?;
		}
		self.kind_list()?;
		self.kind()
	}

	fn generic_list(&mut self) -> Option<()> {
		while !self.cursor.eat(END) {
			if self.cursor.eat(b'L') {
				let _: usize = self.cursor.base_62()?;
			} else if self.cursor.eat(b'K') {
				self.constant()?;
			} else {
				self.kind()?;
			}
		}
		Some(())
	}

	fn implementation(&mut self) -> Option<()> {
		self.cursor.disambiguator()?;
		self.silent(Self::path)
	}

	fn kind(&mut self) -> Option<()> {
		self.nested(Self::kind_body)
	}

	fn kind_body(&mut self) -> Option<()> {
		if self.starts_path() {
			return self.path();
		}
		match self.cursor.next()? {
			b'A' => {
				self.wrapped("[", Self::kind, "]")?;
				self.constant()
			}
			b'B' => self.back(Self::kind),
			b'D' => self.wrapped("dyn ", Self::bound_list, ""),
			b'F' => self.wrapped("fn", Self::silent_function, ""),
			b'O' => self.wrapped("*mut ", Self::kind, ""),
			b'P' => self.wrapped("*const ", Self::kind, ""),
			b'Q' => self.wrapped("&mut ", Self::lent, ""),
			b'R' => self.wrapped("&", Self::lent, ""),
			b'S' => self.wrapped("[", Self::kind, "]"),
			b'T' => self.wrapped("(", Self::told_kind_list, ")"),
			letter => self.tell_basic(letter),
		}
	}

	fn kind_list(&mut self) -> Option<()> {
		while !self.cursor.eat(END) {
			self.kind()?;
		}
		Some(())
	}

	fn lent(&mut self) -> Option<()> {
		if self.cursor.eat(b'L') {
			let _: usize = self.cursor.base_62()?;
		}
		self.kind()
	}

	fn nested(&mut self, read: fn(&mut Self) -> Option<()>) -> Option<()> {
		self.step = self.step.saturating_add(1);
		self.depth = self.depth.saturating_add(1);
		if self.depth > DEEPEST || self.step > MOST_STEP || self.text.len() > LONGEST {
			return None;
		}
		read(self)?;
		self.depth = self.depth.saturating_sub(1);
		Some(())
	}

	fn nested_name(&mut self) -> Option<()> {
		let space = self.cursor.next()?;
		self.path()?;
		let name = self.cursor.identifier()?;
		self.tell("::");
		match space {
			b'C' => self.tell("{closure}"),
			b'S' => self.tell("{shim}"),
			_ => self.tell(name),
		}
		Some(())
	}

	fn path(&mut self) -> Option<()> {
		self.nested(Self::path_body)
	}

	fn path_body(&mut self) -> Option<()> {
		match self.cursor.next()? {
			b'B' => self.back(Self::path),
			b'C' => {
				let name = self.cursor.identifier()?;
				self.tell(name);
				Some(())
			}
			b'I' => {
				self.path()?;
				self.silent(Self::generic_list)
			}
			b'M' => {
				self.implementation()?;
				self.kind()
			}
			b'N' => self.nested_name(),
			b'X' => {
				self.implementation()?;
				self.trait_pair()
			}
			b'Y' => self.trait_pair(),
			_ => None,
		}
	}

	fn silent(&mut self, read: fn(&mut Self) -> Option<()>) -> Option<()> {
		let was_silent = self.is_silent;
		self.is_silent = true;
		read(self)?;
		self.is_silent = was_silent;
		Some(())
	}

	fn silent_function(&mut self) -> Option<()> {
		self.silent(Self::function)
	}

	fn starts_path(&self) -> bool {
		self.cursor
			.name
			.get(self.cursor.at)
			.is_some_and(|letter| b"CIMNXY".contains(letter))
	}

	fn tell(&mut self, text: &str) {
		if !self.is_silent {
			self.text.push_str(text);
		}
	}

	fn tell_basic(&mut self, letter: u8) -> Option<()> {
		self.tell(basic_type(letter)?);
		Some(())
	}

	fn told_kind_list(&mut self) -> Option<()> {
		let mut is_first = true;
		while !self.cursor.eat(END) {
			if !is_first {
				self.tell(", ");
			}
			is_first = false;
			self.kind()?;
		}
		Some(())
	}

	fn trait_pair(&mut self) -> Option<()> {
		self.tell("<");
		self.kind()?;
		self.tell(" as ");
		self.path()?;
		self.tell(">");
		Some(())
	}

	fn wrapped(
		&mut self,
		before: &str,
		read: fn(&mut Self) -> Option<()>,
		after: &str,
	) -> Option<()> {
		self.tell(before);
		read(self)?;
		self.tell(after);
		Some(())
	}
}

pub(crate) fn v0_path(name: &[u8]) -> Option<String> {
	let mut reader = V0Reader {
		cursor: V0Cursor { at: 0, name },
		depth: 0,
		is_silent: false,
		step: 0,
		text: String::new(),
	};
	reader.path()?;
	Some(reader.text)
}
