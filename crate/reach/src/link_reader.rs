use std::ffi::{OsStr, OsString};
use std::os::unix::ffi::OsStrExt as _;
use std::path::{Path, PathBuf};

use crate::link_input::{input, library_name_list};
use crate::linker_option::{LibraryState, library_state, read_file};
use crate::plain_argument::{joined, plain_argument_list};
use crate::{Link, LinkInput};

const FOLDER_OPTION: &[u8] = b"-L";
const LIBRARY_OPTION: &[u8] = b"-l";
const OUTPUT_OPTION: &[u8] = b"-o";
const STATIC_PROGRAM_LIST: [&str; 2] = ["-static", "-static-pie"];

struct Reader<'graph> {
	folder_list: Vec<PathBuf>,
	is_file: &'graph dyn Fn(&Path) -> bool,
	is_static: bool,
	link: Link,
	saved_list: Vec<bool>,
}

impl Reader<'_> {
	fn library(&mut self, name: &[u8]) {
		let name_list = library_name_list(name, self.is_static);
		let path = self
			.folder_list
			.iter()
			.flat_map(|folder| name_list.iter().map(|file| folder.join(file)))
			.find(|path| (self.is_file)(path));
		match path {
			Some(found) => self.link.input_list.push(input(found)),
			None if self.is_static && !name.starts_with(b":") => {
				let file = joined(&[b":lib", name, b".a"]);
				self.link.unfound_list.push(file);
			}
			None => self.link.unfound_list.push(joined(&[name])),
		}
	}

	fn read(&mut self, argument: OsString, rest: &mut impl Iterator<Item = OsString>) {
		let text = argument.as_bytes();
		if text.starts_with(FOLDER_OPTION) {
			return;
		}
		if text == OUTPUT_OPTION {
			self.link.output = rest.next().map(PathBuf::from);
		} else if let Some(name) = text.strip_prefix(LIBRARY_OPTION) {
			self.link.argument_list.push(argument.clone());
			self.library(name);
		} else if let Some((option, path)) = read_file(text, self.is_file) {
			self.link.argument_list.push(joined(&[b"--", option]));
			self.link
				.input_list
				.push(LinkInput::NameFile(path.to_owned()));
		} else if text.starts_with(b"-") {
			self.set_state(library_state(text));
			self.link.argument_list.push(argument);
		} else if (self.is_file)(Path::new(&argument)) {
			self.link.input_list.push(input(PathBuf::from(argument)));
		} else {
			self.link.argument_list.push(argument);
		}
	}

	fn set_state(&mut self, state: Option<LibraryState>) {
		self.is_static = match state {
			None => self.is_static,
			Some(LibraryState::Dynamic) => false,
			Some(LibraryState::Restored) => self.saved_list.pop().unwrap_or(self.is_static),
			Some(LibraryState::Saved) => {
				self.saved_list.push(self.is_static);
				self.is_static
			}
			Some(LibraryState::Static) => true,
		};
	}
}

fn folder_list(argument_list: &[OsString]) -> Vec<PathBuf> {
	argument_list
		.iter()
		.filter_map(|argument| argument.as_bytes().strip_prefix(FOLDER_OPTION))
		.map(|folder| PathBuf::from(OsStr::from_bytes(folder)))
		.collect()
}

pub(crate) fn read_link(argument_list: &[OsString], is_file: &dyn Fn(&Path) -> bool) -> Link {
	let plain_list = plain_argument_list(argument_list);
	let mut reader = Reader {
		folder_list: folder_list(&plain_list),
		is_file,
		is_static: argument_list
			.iter()
			.any(|argument| STATIC_PROGRAM_LIST.iter().any(|word| argument == word)),
		link: Link::default(),
		saved_list: Vec::new(),
	};
	let mut rest = plain_list.into_iter();
	while let Some(argument) = rest.next() {
		reader.read(argument, &mut rest);
	}
	reader.link
}
