use std::io;
use std::path::Path;

use once::{Key, KeyEncoder};
use serde::{Deserialize, Serialize};
use source::{RULE_TEXT, directive_list};

use crate::{DartFile, DartTree, PackageMemory};

const DOMAIN: &str = "dart-edge";
const VERSION: u32 = 1;

#[derive(Debug, Deserialize, Serialize)]
pub(crate) struct Edge {
	pub has_unreadable: bool,
	pub uri_list: Vec<String>,
}

#[derive(Clone, Copy)]
pub(crate) struct EdgeMemory<'graph> {
	pub memory: &'graph dyn PackageMemory,
	pub tree: &'graph dyn DartTree,
}

impl Edge {
	fn of(file: &DartFile) -> Self {
		let text = String::from_utf8_lossy(&file.byte_list);
		let Some(directive_list) = directive_list(&text) else {
			return Self {
				has_unreadable: true,
				uri_list: Vec::new(),
			};
		};
		let (odd_list, uri_list): (Vec<String>, Vec<String>) = directive_list
			.into_iter()
			.flat_map(|directive| directive.uri_list)
			.partition(|uri| uri.contains(is_unreadable));
		Self {
			has_unreadable: !odd_list.is_empty(),
			uri_list,
		}
	}
}

impl EdgeMemory<'_> {
	pub(crate) fn edge(&self, path: &Path) -> io::Result<Option<(Key, Edge)>> {
		let Some(content) = self.tree.content(path)? else {
			return Ok(None);
		};
		if let Some(known) = self.recalled(&content) {
			return Ok(Some((content, known)));
		}
		let Some(file) = self.tree.read(path)? else {
			return Ok(None);
		};
		let edge = Edge::of(&file);
		if let Ok(value) = serde_json::to_vec(&edge) {
			let _: Option<()> = self.memory.keep(&name(&file.content), &value).ok();
		}
		Ok(Some((file.content, edge)))
	}

	fn recalled(&self, content: &Key) -> Option<Edge> {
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
