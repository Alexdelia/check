use std::io;
use std::path::Path;

use once::{Key, KeyEncoder};
use source::{RULE_TEXT, directive_list};

use crate::{DartFile, DartTree, PackageMemory};

const DOMAIN: &str = "dart-edge";
const VERSION: u32 = 1;

pub(crate) type UriList = Option<Vec<String>>;

#[derive(Clone, Copy)]
pub(crate) struct EdgeMemory<'graph> {
	pub memory: &'graph dyn PackageMemory,
	pub tree: &'graph dyn DartTree,
}

impl EdgeMemory<'_> {
	pub(crate) fn edge(&self, path: &Path) -> io::Result<Option<(Key, UriList)>> {
		let Some(content) = self.tree.content(path)? else {
			return Ok(None);
		};
		if let Some(known) = self.recalled(&content) {
			return Ok(Some((content, known)));
		}
		let Some(file) = self.tree.read(path)? else {
			return Ok(None);
		};
		let uri_list = uri_list(&file);
		if let Ok(value) = serde_json::to_vec(&uri_list) {
			let _: Option<()> = self.memory.keep(&name(&file.content), &value).ok();
		}
		Ok(Some((file.content, uri_list)))
	}

	fn recalled(&self, content: &Key) -> Option<UriList> {
		let value = self.memory.value(&name(content)).ok()??;
		serde_json::from_slice(&value).ok()
	}
}

const fn is_unreadable(letter: char) -> bool {
	letter == char::REPLACEMENT_CHARACTER || letter.is_control()
}

fn name(content: &Key) -> Key {
	let mut encoder = KeyEncoder::new(DOMAIN, VERSION);
	encoder.push_text(RULE_TEXT);
	encoder.push_text(include_str!("edge_memory.rs"));
	encoder.push_key(content);
	encoder.key()
}

fn uri_list(file: &DartFile) -> UriList {
	let text = String::from_utf8_lossy(&file.byte_list);
	let found_list: Vec<String> = directive_list(&text)?
		.into_iter()
		.flat_map(|directive| directive.uri_list)
		.collect();
	let is_whole = found_list.iter().all(|uri| !uri.contains(is_unreadable));
	is_whole.then_some(found_list)
}
