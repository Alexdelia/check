use std::collections::{BTreeMap, BTreeSet};
use std::os::unix::ffi::OsStrExt as _;
use std::path::PathBuf;

use once::{Key, KeyEncoder};

const DOMAIN: &str = "dart-closure";
const VERSION: u32 = 1;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Closure {
	pub key: Key,
	pub path_set: BTreeSet<PathBuf>,
}

impl Closure {
	pub(crate) fn new(
		content_map: BTreeMap<PathBuf, Option<Key>>,
		unknown_set: &BTreeSet<String>,
	) -> Self {
		let mut encoder = KeyEncoder::new(DOMAIN, VERSION);
		encoder.push_count(content_map.len());
		for (path, content) in &content_map {
			encoder.push_byte_list(path.as_os_str().as_bytes());
			encoder.push_count(usize::from(content.is_some()));
			if let Some(id) = content {
				encoder.push_key(id);
			}
		}
		encoder.push_count(unknown_set.len());
		for uri in unknown_set {
			encoder.push_text(uri);
		}
		Self {
			key: encoder.key(),
			path_set: content_map.into_keys().collect(),
		}
	}
}
