use std::collections::BTreeMap;
use std::ffi::{OsStr, OsString};
use std::ops::Range;
use std::os::unix::ffi::OsStrExt as _;
use std::path::{Path, PathBuf};

use once::Key;

use crate::Undecided;
use crate::linker_option::{is_rewiring, plain_argument_list};

const ARCHIVE_EXTENSION_LIST: [&str; 2] = ["a", "rlib"];
const DYNAMIC_WORD_LIST: [&[u8]; 3] = [b"-Bdynamic", b"-call_shared", b"-dy"];
const FOLDER_OPTION: &[u8] = b"-L";
const LIBRARY_OPTION: &[u8] = b"-l";
const OUTPUT_OPTION: &[u8] = b"-o";
const SHARED_MARK: &[u8] = b".so";
const STATIC_WORD_LIST: [&[u8]; 4] = [b"-Bstatic", b"-dn", b"-non_shared", b"-static"];
const TOOLCHAIN_FOLDER_LIST: [&str; 2] = ["lib", "rustlib"];

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum LinkInput {
	Archive(PathBuf),
	Object(PathBuf),
	Shared(PathBuf),
	Toolchain(PathBuf),
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Link {
	pub argument_list: Vec<OsString>,
	pub descriptor_line: Option<Range<usize>>,
	pub input_list: Vec<LinkInput>,
	pub library_map: BTreeMap<PathBuf, Key>,
	pub output: Option<PathBuf>,
	pub unfound_list: Vec<OsString>,
}

struct Reader<'graph> {
	folder_list: Vec<PathBuf>,
	is_file: &'graph dyn Fn(&Path) -> bool,
	is_static: bool,
	link: Link,
}

impl Link {
	#[must_use]
	pub fn new(argument_list: &[OsString], is_file: &dyn Fn(&Path) -> bool) -> Self {
		let plain_list = plain_argument_list(argument_list);
		let mut reader = Reader {
			folder_list: folder_list(&plain_list),
			is_file,
			is_static: false,
			link: Self::default(),
		};
		let mut rest = plain_list.into_iter();
		while let Some(argument) = rest.next() {
			reader.read(argument, &mut rest);
		}
		reader.link
	}

	pub(crate) fn rewired(&self) -> Result<(), Undecided> {
		self.argument_list
			.iter()
			.find(|argument| is_rewiring(argument.as_bytes()))
			.map_or(Ok(()), |argument| {
				Err(Undecided::Rewired(argument.to_string_lossy().into_owned()))
			})
	}
}

impl Reader<'_> {
	fn library(&mut self, name: &[u8]) {
		let is_static = self.is_static;
		let name_list: Vec<OsString> = name.strip_prefix(b":").map_or_else(
			|| {
				let shared = (!is_static).then(|| joined(&[b"lib", name, b".so"]));
				shared
					.into_iter()
					.chain([joined(&[b"lib", name, b".a"])])
					.collect()
			},
			|file| vec![joined(&[file])],
		);
		let path = self
			.folder_list
			.iter()
			.flat_map(|folder| name_list.iter().map(|file| folder.join(file)))
			.find(|path| (self.is_file)(path));
		match path {
			Some(found) => self.link.input_list.push(input(found)),
			None => self.link.unfound_list.push(joined(&[name])),
		}
	}

	fn read(&mut self, argument: OsString, rest: &mut impl Iterator<Item = OsString>) {
		let text = argument.as_bytes();
		if let Some(folder) = text.strip_prefix(FOLDER_OPTION) {
			if folder.is_empty() {
				drop(rest.next());
			}
		} else if text == OUTPUT_OPTION {
			self.link.output = rest.next().map(PathBuf::from);
		} else if let Some(name) = text.strip_prefix(LIBRARY_OPTION) {
			let next = name.is_empty().then(|| rest.next()).flatten();
			let known = next.unwrap_or_else(|| joined(&[name]));
			self.link
				.argument_list
				.push(joined(&[LIBRARY_OPTION, known.as_bytes()]));
			self.library(known.as_bytes());
		} else if text.starts_with(b"-") {
			self.is_static = STATIC_WORD_LIST.contains(&text)
				|| self.is_static && !DYNAMIC_WORD_LIST.contains(&text);
			self.link.argument_list.push(argument);
		} else if (self.is_file)(Path::new(&argument)) {
			self.link.input_list.push(input(PathBuf::from(argument)));
		} else {
			self.link.argument_list.push(argument);
		}
	}
}

fn folder_list(argument_list: &[OsString]) -> Vec<PathBuf> {
	let mut found = Vec::new();
	let mut rest = argument_list.iter();
	while let Some(argument) = rest.next() {
		match argument.as_bytes().strip_prefix(FOLDER_OPTION) {
			Some([]) => found.extend(rest.next().map(PathBuf::from)),
			Some(folder) => found.push(PathBuf::from(OsStr::from_bytes(folder))),
			None => {}
		}
	}
	found
}

fn input(path: PathBuf) -> LinkInput {
	let is_archive = path.extension().is_some_and(|extension| {
		ARCHIVE_EXTENSION_LIST
			.iter()
			.any(|known| extension == *known)
	});
	let name = path.file_name().map_or(&[][..], OsStr::as_bytes);
	if is_of_toolchain(&path) {
		LinkInput::Toolchain(path)
	} else if is_archive {
		LinkInput::Archive(path)
	} else if name
		.windows(SHARED_MARK.len())
		.any(|part| part == SHARED_MARK)
	{
		LinkInput::Shared(path)
	} else {
		LinkInput::Object(path)
	}
}

fn is_of_toolchain(path: &Path) -> bool {
	let part_list: Vec<&OsStr> = path.iter().collect();
	part_list.windows(TOOLCHAIN_FOLDER_LIST.len()).any(|pair| {
		pair.iter()
			.zip(TOOLCHAIN_FOLDER_LIST)
			.all(|(part, name)| *part == name)
	})
}

pub(crate) fn joined(part_list: &[&[u8]]) -> OsString {
	OsStr::from_bytes(&part_list.concat()).to_owned()
}
