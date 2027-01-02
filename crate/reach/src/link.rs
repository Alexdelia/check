use std::collections::{BTreeMap, BTreeSet};
use std::ffi::{OsStr, OsString};
use std::io;
use std::ops::Range;
use std::os::unix::ffi::OsStrExt as _;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use object::{AtomTable, library_name};
use once::{Key, KeyEncoder};

use crate::content_reader::{content_table, must_know_toolchain_file};
use crate::key::VERSION;
use crate::link_input::{input, library_name_list};
use crate::link_reader::read_link;
use crate::linker_option::is_rewiring;
use crate::linker_script::linked_name_list;
use crate::{LinkInput, Undecided};

const LIBRARY_OPTION: &[u8] = b"-l";
const PROGRAM_MAGIC: &[u8] = b"\x7fELF";

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Link {
	pub argument_list: Vec<OsString>,
	pub content_map: BTreeMap<PathBuf, Key>,
	pub descriptor_line: Option<Range<usize>>,
	pub input_list: Vec<LinkInput>,
	pub known_list: Vec<Arc<AtomTable>>,
	pub library_name_set: BTreeSet<OsString>,
	pub output: Option<PathBuf>,
	pub unfound_list: Vec<OsString>,
}

impl Link {
	#[must_use]
	pub fn new(argument_list: &[OsString], is_file: &dyn Fn(&Path) -> bool) -> Self {
		read_link(argument_list, is_file)
	}

	pub fn read_content(&mut self, read: &dyn Fn(&Path) -> io::Result<Vec<u8>>) {
		let mut next = 0;
		while let Some(found) = self.input_list.get(next).cloned() {
			next = next.saturating_add(1);
			if let LinkInput::Toolchain(path) = &found
				&& must_know_toolchain_file(self, path)
				&& let Ok(content) = read(path)
			{
				self.known_list
					.extend(content_table(&content).map(Arc::new));
			}
			let (LinkInput::NameFile(path) | LinkInput::Shared(path)) = &found else {
				continue;
			};
			if self.content_map.contains_key(path) {
				continue;
			}
			let Ok(content) = read(path) else {
				continue;
			};
			let mut encoder = KeyEncoder::new("check-reach-file", VERSION);
			encoder.push_byte_list(&content);
			let _: Option<Key> = self.content_map.insert(path.clone(), encoder.key());
			if let Some(table) = content_table(&content) {
				self.known_list.push(Arc::new(table));
				continue;
			}
			if content.starts_with(PROGRAM_MAGIC) {
				let name = library_name(&content).map_or(path.as_os_str(), OsStr::from_bytes);
				self.library_name_set.extend(file_name(name));
				continue;
			}
			if matches!(found, LinkInput::Shared(_)) {
				let folder = path.parent().unwrap_or_else(|| Path::new(""));
				let linked = linked_name_list(&content);
				self.input_list.extend(
					linked
						.iter()
						.map(|name| script_input(folder, name.as_bytes(), read)),
				);
			}
		}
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

pub(crate) fn file_name(path: &OsStr) -> Option<OsString> {
	Path::new(path).file_name().map(OsStr::to_owned)
}

fn script_input(
	folder: &Path,
	name: &[u8],
	read: &dyn Fn(&Path) -> io::Result<Vec<u8>>,
) -> LinkInput {
	let name_list = name.strip_prefix(LIBRARY_OPTION).map_or_else(
		|| library_name_list(&[b":", name].concat(), false),
		|library| library_name_list(library, false),
	);
	let path_list: Vec<PathBuf> = name_list.iter().map(|file| folder.join(file)).collect();
	let known = path_list.iter().find(|path| read(path).is_ok());
	let path = known
		.or_else(|| path_list.first())
		.cloned()
		.unwrap_or_default();
	match input(path) {
		LinkInput::Shared(shared) => LinkInput::Shared(shared),
		LinkInput::Archive(file)
		| LinkInput::NameFile(file)
		| LinkInput::Object(file)
		| LinkInput::Toolchain(file) => LinkInput::NameFile(file),
	}
}
