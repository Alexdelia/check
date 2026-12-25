use std::cell::Cell;
use std::ffi::OsStr;
use std::os::unix::ffi::OsStrExt as _;
use std::path::Path;

use crate::Listing;
use crate::named_path::{NamedPath, SourceScan, exact_scan, is_source, source_scan};

const FIELD_END: u8 = 0;
const RULE_TEXT_LIST: &[&str] = &[
	include_str!("folder_walk.rs"),
	include_str!("name_pattern.rs"),
	include_str!("named_path.rs"),
	include_str!("relative_path.rs"),
	include_str!("scan_memory.rs"),
];

pub trait ScanMemory {
	fn keep(&self, question: &ScanQuestion<'_>, answer: &[u8]);

	fn recall(&self, question: &ScanQuestion<'_>) -> Option<Vec<u8>>;
}

#[derive(Clone, Copy, Debug)]
pub struct ScanQuestion<'question> {
	pub candidate_list: &'question [&'question Path],
	pub is_exact: bool,
	pub rule_text_list: &'static [&'static str],
	pub source_list: &'question [&'question Path],
}

pub(crate) fn answer(scan: &SourceScan) -> Vec<u8> {
	let mut byte_list = vec![u8::from(scan.walks_in_example)];
	for named in &scan.named_list {
		byte_list.push(u8::from(named.by_name));
		for path in [&named.source, &named.target] {
			byte_list.extend_from_slice(path.as_os_str().as_bytes());
			byte_list.push(FIELD_END);
		}
	}
	byte_list
}

pub(crate) fn remembered_scan(
	listing: &Listing<'_>,
	memory: Option<&dyn ScanMemory>,
	candidate_list: &[&Path],
	is_exact: bool,
) -> SourceScan {
	let scanned = |known: &Listing<'_>| {
		if is_exact {
			exact_scan(known, candidate_list)
		} else {
			source_scan(known, candidate_list)
		}
	};
	let Some(kept) = memory else {
		return scanned(listing);
	};
	let source_list: Vec<&Path> = listing
		.path_list
		.iter()
		.copied()
		.filter(|path| is_source(path))
		.collect();
	let question = ScanQuestion {
		candidate_list,
		is_exact,
		rule_text_list: RULE_TEXT_LIST,
		source_list: &source_list,
	};
	if let Some(known) = kept.recall(&question).and_then(|stored| scan(&stored)) {
		return known;
	}
	let has_read_all = Cell::new(true);
	let fresh = scanned(&Listing {
		path_list: listing.path_list,
		read_list: &|wanted_list| {
			let content_list = (listing.read_list)(wanted_list);
			if content_list.iter().any(Option::is_none) {
				has_read_all.set(false);
			}
			content_list
		},
	});
	if has_read_all.get() {
		kept.keep(&question, &answer(&fresh));
	}
	fresh
}

pub(crate) fn scan(answer: &[u8]) -> Option<SourceScan> {
	let (&walks_in_example, mut rest) = answer.split_first()?;
	let mut named_list = Vec::new();
	while let Some((&by_name, after)) = rest.split_first() {
		let (source, after_source) = path(after)?;
		let (target, after_target) = path(after_source)?;
		named_list.push(NamedPath {
			by_name: flag(by_name)?,
			source: source.to_path_buf(),
			target: target.to_path_buf(),
		});
		rest = after_target;
	}
	Some(SourceScan {
		named_list,
		walks_in_example: flag(walks_in_example)?,
	})
}

const fn flag(byte: u8) -> Option<bool> {
	match byte {
		0 => Some(false),
		1 => Some(true),
		_ => None,
	}
}

fn path(byte_list: &[u8]) -> Option<(&Path, &[u8])> {
	let end = byte_list.iter().position(|&byte| byte == FIELD_END)?;
	let (name, rest) = byte_list.split_at_checked(end)?;
	Some((Path::new(OsStr::from_bytes(name)), rest.get(1..)?))
}
