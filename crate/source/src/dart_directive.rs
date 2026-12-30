use crate::dart_lexer::{DartLexer, DartToken};

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Directive {
	pub kind: DirectiveKind,
	pub uri_list: Vec<String>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DirectiveKind {
	Export,
	Import,
	Part,
	PartOf,
}

#[derive(Debug)]
struct DirectiveReader<'text> {
	lexer: DartLexer<'text>,
	token: DartToken<'text>,
}

#[derive(Debug)]
enum Head {
	Declaration,
	Directive(Directive),
	Library,
}

impl DirectiveReader<'_> {
	fn addressed(&mut self, kind: DirectiveKind) -> Option<Head> {
		let mut uri_list = vec![self.uri()?];
		loop {
			match self.token {
				DartToken::Sign(';') => {
					self.advance();
					return Some(Head::Directive(Directive { kind, uri_list }));
				}
				DartToken::Word("if") => {
					self.advance();
					self.group('(', ')')?;
					uri_list.push(self.uri()?);
				}
				DartToken::Sign(',' | '.') | DartToken::Word(_) => self.advance(),
				DartToken::Broken | DartToken::End | DartToken::Sign(_) | DartToken::Text(_) => {
					return None;
				}
			}
		}
	}

	fn advance(&mut self) {
		self.token = self.lexer.next_token();
	}

	fn annotation(&mut self) -> Option<()> {
		self.advance();
		self.dotted_name()?;
		if self.token == DartToken::Sign('<') {
			self.group('<', '>')?;
			if self.token == DartToken::Sign('.') {
				self.advance();
				self.dotted_name()?;
			}
		}
		if self.token == DartToken::Sign('(') {
			self.group('(', ')')?;
		}
		Some(())
	}

	fn dotted_name(&mut self) -> Option<()> {
		loop {
			let DartToken::Word(_) = self.token else {
				return None;
			};
			self.advance();
			if self.token != DartToken::Sign('.') {
				return Some(());
			}
			self.advance();
		}
	}

	fn group(&mut self, open: char, close: char) -> Option<()> {
		let mut depth = 0_usize;
		loop {
			match self.token {
				DartToken::Broken | DartToken::End => return None,
				DartToken::Sign(sign) if sign == open => depth = depth.saturating_add(1),
				DartToken::Sign(sign) if sign == close => depth = depth.saturating_sub(1),
				DartToken::Sign(_) | DartToken::Text(_) | DartToken::Word(_) => {}
			}
			if depth == 0 {
				self.advance();
				return Some(());
			}
			self.advance();
		}
	}

	fn head(&mut self) -> Option<Head> {
		while self.token == DartToken::Sign('@') {
			self.annotation()?;
		}
		let word = match self.token {
			DartToken::Word(word) => word,
			DartToken::End | DartToken::Sign('(') => return Some(Head::Declaration),
			DartToken::Broken | DartToken::Sign(_) | DartToken::Text(_) => return None,
		};
		self.advance();
		match (word, &self.token) {
			(_, DartToken::Broken) => None,
			("augment", DartToken::Word("library")) => {
				self.advance();
				self.addressed(DirectiveKind::PartOf)
			}
			("export", DartToken::Text(_)) => self.addressed(DirectiveKind::Export),
			("import", DartToken::Text(_)) => self.addressed(DirectiveKind::Import),
			("import", DartToken::Word("augment")) => {
				self.advance();
				self.addressed(DirectiveKind::Import)
			}
			("library", DartToken::Sign(';') | DartToken::Word(_)) => Some(self.library()),
			("part", DartToken::Text(_)) => self.addressed(DirectiveKind::Part),
			("part", DartToken::Word("of")) => {
				self.advance();
				self.part_of()
			}
			_ => Some(Head::Declaration),
		}
	}

	fn library(&mut self) -> Head {
		if self.token != DartToken::Sign(';') && self.dotted_name().is_none() {
			return Head::Declaration;
		}
		if self.token != DartToken::Sign(';') {
			return Head::Declaration;
		}
		self.advance();
		Head::Library
	}

	fn part_of(&mut self) -> Option<Head> {
		match self.token {
			DartToken::Text(_) => self.addressed(DirectiveKind::PartOf),
			DartToken::Word(_) => {
				self.dotted_name()?;
				(self.token == DartToken::Sign(';')).then(|| {
					self.advance();
					Head::Directive(Directive {
						kind: DirectiveKind::PartOf,
						uri_list: Vec::new(),
					})
				})
			}
			DartToken::Broken | DartToken::End | DartToken::Sign(_) => Some(Head::Declaration),
		}
	}

	fn uri(&mut self) -> Option<String> {
		let mut uri = String::new();
		let mut is_found = false;
		while let DartToken::Text(text) = &self.token {
			uri.push_str(text.as_deref()?);
			is_found = true;
			self.advance();
		}
		is_found.then_some(uri)
	}
}

#[must_use]
pub fn directive_list(text: &str) -> Option<Vec<Directive>> {
	let mut lexer = DartLexer::new(text);
	let token = lexer.next_token();
	let mut reader = DirectiveReader { lexer, token };
	let mut found_list = Vec::new();
	loop {
		match reader.head()? {
			Head::Declaration => return Some(found_list),
			Head::Directive(directive) => found_list.push(directive),
			Head::Library => {}
		}
	}
}
