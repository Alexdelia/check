use std::env;
use std::ffi::OsStr;
use std::fs;
use std::io::{BufRead as _, BufReader, Read as _};
use std::os::unix::ffi::OsStrExt as _;
use std::path::Path;

use workspace::ShellState;

use crate::missing_program::program_help;

const CARRIAGE_RETURN: &str = "\\r";
const ENV: &str = "env";
const FILE_HELP: &str =
	"change the first line of the script: `#!/usr/bin/env NAME` finds NAME on the PATH";
const LINE_END_HELP: &str = "its first line ends with CR LF: save the script with LF line ends";
const LINE_LIMIT: u64 = 4096;
const MARK: &[u8] = b"#!";
const MEANING_LIST: &[u8] = b"\"'$#\\";
const SPLIT_OPTION_LIST: [&[u8]; 2] = [b"--split-string=", b"-S"];

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum LostInterpreter {
	File(String),
	Program(String),
}

impl LostInterpreter {
	pub(crate) fn cause(&self) -> String {
		match self {
			Self::File(path) => format!("its interpreter {path} is not there"),
			Self::Program(name) => {
				format!("its interpreter {name} is not on the PATH of the check")
			}
		}
	}

	pub(crate) fn help(&self, shell: &ShellState) -> String {
		match self {
			Self::File(name) | Self::Program(name) if name.ends_with(CARRIAGE_RETURN) => {
				LINE_END_HELP.to_owned()
			}
			Self::File(_) => FILE_HELP.to_owned(),
			Self::Program(name) if name.contains(' ') => {
				format!("change the first line of the script: `#!/usr/bin/env -S {name}`")
			}
			Self::Program(name) => program_help(shell, name),
		}
	}

	pub(crate) fn name(&self) -> &str {
		match self {
			Self::File(name) | Self::Program(name) => name,
		}
	}

	pub(crate) fn of(program: &Path, search_path: Option<&OsStr>) -> Option<Self> {
		let line = first_line(program)?;
		let text = trimmed(line.strip_prefix(MARK)?);
		let end = text.iter().position(|byte| is_space(*byte));
		let (word, rest) = text.split_at(end.unwrap_or(text.len()));
		let interpreter = Path::new(OsStr::from_bytes(word));
		if !interpreter.is_absolute() {
			return None;
		}
		if fs::metadata(interpreter).is_err() {
			return Some(Self::File(word.escape_ascii().to_string()));
		}
		if interpreter.file_name() != Some(OsStr::new(ENV)) {
			return None;
		}
		let name = searched_name(trimmed(rest))?;
		(!is_on_path(name, search_path?)).then(|| Self::Program(name.escape_ascii().to_string()))
	}
}

fn first_line(program: &Path) -> Option<Vec<u8>> {
	let file = fs::File::open(program).ok()?;
	let mut line = Vec::new();
	let _: usize = BufReader::new(file.take(LINE_LIMIT))
		.read_until(b'\n', &mut line)
		.ok()?;
	if line.last() == Some(&b'\n') {
		let _: Option<u8> = line.pop();
	}
	Some(line)
}

fn is_on_path(name: &[u8], search_path: &OsStr) -> bool {
	env::split_paths(search_path).any(|folder| folder.join(OsStr::from_bytes(name)).is_file())
}

const fn is_space(byte: u8) -> bool {
	matches!(byte, b' ' | b'\t')
}

fn searched_name(argument: &[u8]) -> Option<&[u8]> {
	let split = SPLIT_OPTION_LIST
		.iter()
		.find_map(|option| argument.strip_prefix(*option));
	let name = match split {
		None => argument,
		Some(text) if text.iter().any(|byte| MEANING_LIST.contains(byte)) => return None,
		Some(text) => text
			.split(|byte| is_space(*byte))
			.find(|word| !word.is_empty() && !word.contains(&b'='))?,
	};
	let is_name = !name.is_empty() && !name.starts_with(b"-") && !name.contains(&b'=');
	(is_name && !name.contains(&b'/')).then_some(name)
}

fn trimmed(text: &[u8]) -> &[u8] {
	let is_word = |byte: &u8| !is_space(*byte);
	let start = text.iter().position(is_word).unwrap_or(text.len());
	let end = text
		.iter()
		.rposition(is_word)
		.map_or(start, |last| last.saturating_add(1));
	text.get(start..end).unwrap_or_default()
}
