use crate::regex_class::class;
use crate::regex_flag::RegexFlag;
use crate::regex_letter::{LetterScope, escaped_letter, octal_letter, written};
use crate::regex_reader::RegexReader;
use crate::regex_repeat::repeat_range;

const DECIMAL: u32 = 10;
const NOTHING_REPEATED: &str = "repeats nothing with '*', '+', '?' or '{..}'";
const OCTAL: u32 = 8;
const OPEN_GROUP: &str = "holds a '(' that is not closed";
const UNKNOWN_GROUP: &str = "names a group that does not stand before it";

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Before {
	Nothing,
	Part,
	Repeat,
}

struct Level {
	after: Before,
	flag: RegexFlag,
	start: usize,
}

pub(crate) struct PythonRegex<'text> {
	before: Before,
	flag: RegexFlag,
	group_name_list: Vec<Option<&'text str>>,
	level_list: Vec<Level>,
	part_start: usize,
	reader: RegexReader<'text>,
	scope: LetterScope,
	written: String,
}

impl<'text> PythonRegex<'text> {
	fn boundary(&mut self, is_inside: bool) {
		let scope = self.flag.scope(self.scope);
		if self.scope == LetterScope::Plain {
			self.written.push_str(if is_inside { r"\B" } else { r"\b" });
		} else {
			let word = scope.word();
			let (left, right) = if is_inside { ("=", "!") } else { ("!", "=") };
			let text =
				format!("(?:(?<=[{word}])(?{left}[{word}])|(?<![{word}])(?{right}[{word}]))");
			self.written.push_str(&text);
		}
		self.before = Before::Nothing;
	}

	fn close(&mut self) -> Result<(), String> {
		let level = self.level_list.pop().ok_or("holds a ')' without its '('")?;
		self.written.push(')');
		self.before = level.after;
		self.part_start = level.start;
		self.flag = level.flag;
		Ok(())
	}

	fn condition(&mut self) -> Result<(), String> {
		let name = self.reader.until(')').ok_or(OPEN_GROUP)?;
		let number = match name.parse() {
			Ok(number) => self.known(number)?,
			Err(_) => self.named(name)?,
		};
		self.enter(&format!("(?({number})"), Before::Part);
		Ok(())
	}

	fn end(&mut self) {
		self.written
			.push_str(match (self.flag.is_by_line, self.scope) {
				(true, _) => "(?m:$)",
				(false, LetterScope::Plain) => r"\z",
				(false, _) => r"(?:\z|(?=\n\z))",
			});
		self.before = Before::Nothing;
	}

	fn enter(&mut self, start: &str, after: Before) {
		self.level_list.push(Level {
			after,
			flag: self.flag,
			start: self.written.len(),
		});
		self.written.push_str(start);
		self.before = Before::Nothing;
	}

	fn escape(&mut self) -> Result<(), String> {
		let letter = self.reader.next().ok_or("ends with a single '\\'")?;
		if let Some(set) = self.flag.scope(self.scope).set(letter) {
			self.part(&set);
			return Ok(());
		}
		match letter {
			'A' => self.place(r"\A"),
			'B' => self.boundary(true),
			'Z' | 'z' => self.place(r"\z"),
			'b' => self.boundary(false),
			'0' => {
				let found = octal_letter(&mut self.reader, letter)?;
				self.part(&written(found));
			}
			'1'..='9' => self.reference(letter)?,
			_ => {
				let found = escaped_letter(&mut self.reader, letter)?;
				self.part(&written(found));
			}
		}
		Ok(())
	}

	fn group(&mut self) -> Result<(), String> {
		if !self.reader.take('?') {
			self.group_name_list.push(None);
			self.enter("(", Before::Part);
			return Ok(());
		}
		let mut ahead = self.reader.clone();
		match ahead.next().ok_or(OPEN_GROUP)? {
			'#' => {
				let _: &str = ahead.until(')').ok_or(OPEN_GROUP)?;
				self.reader = ahead;
			}
			'(' => {
				self.reader = ahead;
				self.condition()?;
			}
			'>' => {
				self.reader = ahead;
				self.enter("(?>", Before::Part);
			}
			sign @ ('=' | '!') => {
				self.reader = ahead;
				self.enter(&format!("(?{sign}"), Before::Nothing);
			}
			'<' => {
				let sign = ahead
					.next()
					.filter(|sign| ['=', '!'].contains(sign))
					.ok_or("holds '(?<', a named group is '(?P<name>..)'")?;
				self.reader = ahead;
				self.enter(&format!("(?<{sign}"), Before::Nothing);
			}
			'P' => {
				self.reader = ahead;
				self.name()?;
			}
			_ => {
				let mut inner = self.flag;
				let start = inner.scoped(&mut self.reader)?;
				self.enter(&start, Before::Part);
				self.flag = inner;
			}
		}
		Ok(())
	}

	fn item(&mut self, letter: char) -> Result<(), String> {
		match letter {
			'$' => self.end(),
			'(' => self.group()?,
			')' => self.close()?,
			'*' | '+' | '?' => self.repeat(&letter.to_string())?,
			'.' => self.part("."),
			'[' => {
				let found = class(&mut self.reader, self.flag.scope(self.scope))?;
				self.part(&found);
			}
			'\\' => self.escape()?,
			'^' => self.place(if self.flag.is_by_line {
				"(?m:^)"
			} else {
				r"\A"
			}),
			'{' => match repeat_range(&mut self.reader)? {
				Some(range) => self.repeat(&range)?,
				None => self.part(&written(letter)),
			},
			'|' => self.place("|"),
			_ => self.part(&written(letter)),
		}
		Ok(())
	}

	fn known(&self, number: usize) -> Result<usize, String> {
		(1..=self.group_name_list.len())
			.contains(&number)
			.then_some(number)
			.ok_or_else(|| UNKNOWN_GROUP.to_owned())
	}

	fn name(&mut self) -> Result<(), String> {
		if self.reader.take('<') {
			let name = self.reader.until('>').ok_or(OPEN_GROUP)?;
			if name.is_empty() || self.group_name_list.contains(&Some(name)) {
				return Err(format!("names 2 groups '{name}', or 1 without a name"));
			}
			self.group_name_list.push(Some(name));
			self.enter("(", Before::Part);
			return Ok(());
		}
		if !self.reader.take('=') {
			return Err("holds '(?P' without '<name>' or '=name'".to_owned());
		}
		let name = self.reader.until(')').ok_or(OPEN_GROUP)?;
		let number = self.named(name)?;
		self.part(&format!(r"(?:\{number})"));
		Ok(())
	}

	fn named(&self, name: &str) -> Result<usize, String> {
		self.group_name_list
			.iter()
			.position(|known| *known == Some(name))
			.map(|position| position.saturating_add(1))
			.ok_or_else(|| UNKNOWN_GROUP.to_owned())
	}

	fn part(&mut self, text: &str) {
		self.part_start = self.written.len();
		self.written.push_str(text);
		self.before = Before::Part;
	}

	fn place(&mut self, text: &str) {
		self.written.push_str(text);
		self.before = Before::Nothing;
	}

	fn reference(&mut self, first: char) -> Result<(), String> {
		let mut ahead = self.reader.clone();
		if first.is_digit(OCTAL) && ahead.digits(2, OCTAL).len() == 2 {
			let found = octal_letter(&mut self.reader, first)?;
			self.part(&written(found));
			return Ok(());
		}
		let digit_text = format!("{first}{rest}", rest = self.reader.digits(1, DECIMAL));
		let number = self.known(digit_text.parse().map_err(|_error| UNKNOWN_GROUP)?)?;
		self.part(&format!(r"(?:\{number})"));
		Ok(())
	}

	fn repeat(&mut self, range: &str) -> Result<(), String> {
		match self.before {
			Before::Nothing => return Err(NOTHING_REPEATED.to_owned()),
			Before::Part => {}
			Before::Repeat => return Err("repeats a part twice in a row".to_owned()),
		}
		if self.reader.take('+') {
			let part = self.written.split_off(self.part_start);
			self.written.extend(["(?>(?>", &part, ")", range, ")"]);
		} else {
			self.written.push_str(range);
			if self.reader.take('?') {
				self.written.push('?');
			}
		}
		self.before = Before::Repeat;
		Ok(())
	}

	pub(crate) fn translated(text: &'text str, scope: LetterScope) -> Result<String, String> {
		let mut reader = RegexReader::new(text);
		let (flag, header) = RegexFlag::header(&mut reader);
		flag.verify()?;
		let mut regex = Self {
			before: Before::Nothing,
			flag,
			group_name_list: Vec::new(),
			level_list: Vec::new(),
			part_start: 0,
			reader,
			scope,
			written: header,
		};
		loop {
			if regex.flag.is_spaced {
				regex.reader.skip_space();
			}
			let Some(letter) = regex.reader.next() else {
				break;
			};
			regex.item(letter)?;
		}
		if regex.level_list.is_empty() {
			Ok(regex.written)
		} else {
			Err(OPEN_GROUP.to_owned())
		}
	}
}
