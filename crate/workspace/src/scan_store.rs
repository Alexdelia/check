use std::fs;
use std::io;
use std::os::unix::ffi::OsStrExt as _;
use std::path::{Path, PathBuf};

use once::{Key, KeyEncoder};
use setting::{ScanMemory, ScanQuestion};
use tree::EntryKind;

use crate::View;

const CONTENT_DOMAIN: &str = "scan-content";
const KEY_DOMAIN: &str = "scan";
const KEY_VERSION: u32 = 1;

#[derive(Debug)]
pub(crate) struct ScanStore<'store> {
	pub folder: Option<&'store Path>,
	pub view: View<'store>,
}

impl ScanStore<'_> {
	fn key(&self, question: &ScanQuestion<'_>) -> Option<Key> {
		let mut encoder = KeyEncoder::new(KEY_DOMAIN, KEY_VERSION);
		encoder.push_count(question.rule_text_list.len());
		for text in question.rule_text_list {
			encoder.push_text(text);
		}
		encoder.push_count(usize::from(question.is_exact));
		encoder.push_count(question.candidate_list.len());
		for path in question.candidate_list {
			encoder.push_byte_list(path.as_os_str().as_bytes());
		}
		encoder.push_count(question.source_list.len());
		for path in question.source_list {
			let entry = self.view.listing.tree.get(path)?;
			if entry.kind == EntryKind::Symlink {
				return None;
			}
			encoder.push_byte_list(path.as_os_str().as_bytes());
			encoder.push_text(&entry.id.to_string());
		}
		Some(encoder.key())
	}

	fn path(&self, question: &ScanQuestion<'_>) -> Option<PathBuf> {
		let folder = self.folder?;
		Some(folder.join(self.key(question)?.to_string()))
	}
}

impl ScanMemory for ScanStore<'_> {
	fn keep(&self, question: &ScanQuestion<'_>, answer: &[u8]) {
		if let Some(path) = self.path(question) {
			let _: Option<()> = written(&path, answer).ok();
		}
	}

	fn recall(&self, question: &ScanQuestion<'_>) -> Option<Vec<u8>> {
		let stored = fs::read(self.path(question)?).ok()?;
		let end = stored.iter().position(|&byte| byte == b'\n')?;
		let (mark, rest) = stored.split_at_checked(end)?;
		let answer = rest.get(1..)?;
		(mark == content_mark(answer).as_bytes()).then(|| answer.to_vec())
	}
}

fn content_mark(answer: &[u8]) -> String {
	let mut encoder = KeyEncoder::new(CONTENT_DOMAIN, KEY_VERSION);
	encoder.push_byte_list(answer);
	encoder.key().to_string()
}

fn written(path: &Path, answer: &[u8]) -> io::Result<()> {
	if let Some(folder) = path.parent() {
		fs::create_dir_all(folder)?;
	}
	fs::write(
		path,
		[content_mark(answer).as_bytes(), b"\n", answer].concat(),
	)
}
