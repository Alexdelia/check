use std::borrow::Cow;
use std::iter::repeat_n;
use std::os::unix::ffi::OsStrExt as _;
use std::path::Path;
use std::sync::OnceLock;

use fancy_regex::{Error, Regex, RegexBuilder};

use crate::python_regex::PythonRegex;
use crate::regex_letter::LetterScope;

const LINE_END: u8 = b'\n';

pub(crate) struct RegexSearch {
	every: OnceLock<Option<Regex>>,
	plain: OnceLock<Option<Regex>>,
	step_limit: usize,
}

impl RegexSearch {
	pub(crate) fn finds(&self, text: &str, path: &Path) -> Option<bool> {
		let byte_list = path.as_os_str().as_bytes();
		let is_plain = byte_list.is_ascii() && !byte_list.contains(&LINE_END);
		let (regex, scope) = if is_plain {
			(&self.plain, LetterScope::Plain)
		} else {
			(&self.every, LetterScope::Every)
		};
		regex
			.get_or_init(|| compiled(text, scope, self.step_limit).ok())
			.as_ref()?
			.is_match(letters(byte_list).as_ref())
			.ok()
	}

	pub(crate) const fn of(step_limit: usize) -> Self {
		Self {
			every: OnceLock::new(),
			plain: OnceLock::new(),
			step_limit,
		}
	}

	pub(crate) fn read(text: &str, step_limit: usize) -> Result<Self, String> {
		let plain = compiled(text, LetterScope::Plain, step_limit)?;
		Ok(Self {
			plain: OnceLock::from(Some(plain)),
			..Self::of(step_limit)
		})
	}
}

fn compiled(text: &str, scope: LetterScope, step_limit: usize) -> Result<Regex, String> {
	RegexBuilder::new(&PythonRegex::translated(text, scope)?)
		.backtrack_limit(step_limit)
		.build()
		.map_err(|error| match error {
			Error::ParseError(_, cause) => format!("cannot be read: {cause}"),
			Error::CompileError(_) | Error::RuntimeError(_) | _ => {
				format!("cannot be read: {error}")
			}
		})
}

fn letters(path: &[u8]) -> Cow<'_, str> {
	str::from_utf8(path).map_or_else(
		|_error| Cow::Owned(with_sign_per_odd_byte(path)),
		Cow::Borrowed,
	)
}

fn with_sign_per_odd_byte(path: &[u8]) -> String {
	path.utf8_chunks()
		.flat_map(|chunk| {
			let odd = repeat_n(char::REPLACEMENT_CHARACTER, chunk.invalid().len());
			chunk.valid().chars().chain(odd)
		})
		.collect()
}
