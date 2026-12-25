use std::ffi::OsStr;
use std::fs::{self, File};
use std::io::Read as _;
use std::os::unix::ffi::OsStrExt as _;
use std::path::{Path, PathBuf};

use crate::script_package::{node_manifest, python_text};

const DOLLAR: u8 = b'$';
const HEAD_LIMIT: u64 = 0x1_0000;
const INTERPRETER_MARK: &[u8] = b"#!";
const KERNEL_FOLDER_LIST: [&str; 3] = ["/dev", "/proc", "/sys"];
const LAUNCHER: &str = "env";
const LINE_END: u8 = b'\n';
const SLASH: u8 = b'/';

pub(crate) struct Script {
	pub launched: Option<String>,
	pub named_list: Vec<PathBuf>,
	pub package_text: Option<String>,
}

impl Script {
	pub(crate) fn read(path: &Path, real: &Path) -> Option<Self> {
		let head = head(real)?;
		let folder_list: Vec<&Path> = [path.parent(), real.parent()]
			.into_iter()
			.flatten()
			.collect();
		let mut named_list: Vec<PathBuf> = node_manifest(real).into_iter().collect();
		for named in word_list(&head).flat_map(|word| word.path_list(&folder_list)) {
			if !named_list.contains(&named) && is_lasting_file(&named) {
				named_list.push(named);
			}
		}
		Some(Self {
			launched: launched(first_line(&head)),
			named_list,
			package_text: python_text(first_line(&head), real),
		})
	}
}

#[derive(Clone, Copy)]
struct Word<'head> {
	is_variable: bool,
	text: &'head [u8],
}

impl Word<'_> {
	fn path_list(self, folder_list: &[&Path]) -> Vec<PathBuf> {
		let Some(slash) = self.text.iter().position(|byte| *byte == SLASH) else {
			return Vec::new();
		};
		let is_rooted = slash == 0 || self.is_variable;
		let start = if is_rooted { slash } else { 0 };
		let named = Path::new(OsStr::from_bytes(
			self.text.get(start..).unwrap_or_default(),
		));
		let below = named.strip_prefix("/").unwrap_or(named);
		is_rooted
			.then(|| named.to_path_buf())
			.into_iter()
			.chain(folder_list.iter().map(|folder| folder.join(below)))
			.collect()
	}
}

fn first_line(head: &[u8]) -> &[u8] {
	head.split(|byte| *byte == LINE_END)
		.next()
		.unwrap_or_default()
}

fn head(real: &Path) -> Option<Vec<u8>> {
	let mut file = File::open(real).ok()?;
	let mut mark = [0_u8; INTERPRETER_MARK.len()];
	file.read_exact(&mut mark).ok()?;
	if mark != INTERPRETER_MARK {
		return None;
	}
	let mut head = Vec::new();
	let _: usize = file.take(HEAD_LIMIT).read_to_end(&mut head).ok()?;
	Some(head)
}

fn is_lasting_file(path: &Path) -> bool {
	!KERNEL_FOLDER_LIST
		.iter()
		.any(|folder| path.starts_with(folder))
		&& fs::metadata(path).is_ok_and(|metadata| metadata.is_file())
}

const fn is_word_byte(byte: u8) -> bool {
	byte.is_ascii_alphanumeric()
		|| !byte.is_ascii()
		|| matches!(byte, b'-' | b'_' | b'.' | b'+' | b'@' | b'~' | b'%' | b'/')
}

fn launched(line: &[u8]) -> Option<String> {
	let mut word_list = str::from_utf8(line).ok()?.split_whitespace();
	let interpreter = Path::new(word_list.next()?);
	if interpreter.file_name()? != LAUNCHER {
		return None;
	}
	word_list
		.find(|word| !word.starts_with('-') && !word.contains('='))
		.map(str::to_owned)
}

fn word_list(head: &[u8]) -> impl Iterator<Item = Word<'_>> {
	head.split_inclusive(|byte| !is_word_byte(*byte))
		.scan(false, |is_variable, piece| {
			let text = piece
				.split_last()
				.filter(|(last, _)| !is_word_byte(**last))
				.map_or(piece, |(_, before)| before);
			let word = Word {
				is_variable: *is_variable,
				text,
			};
			*is_variable = piece.last() == Some(&DOLLAR);
			Some(word)
		})
}
