use std::cell::Cell;
use std::ffi::OsStr;
use std::os::unix::ffi::OsStrExt as _;
use std::path::Path;

use crate::Listing;
use crate::named_path::{NamedPath, SourceScan, exact_scan, is_source, source_scan};
use crate::source_sign::SourceSign;

const BY_NAME: u8 = 1;
const BY_PATH: u8 = 0;
const FIELD_END: u8 = 0;
const FORMAT: u8 = 5;
const RULE_TEXT_LIST: &[&str] = &[
	include_str!("name_pattern.rs"),
	include_str!("named_path.rs"),
	include_str!("relative_path.rs"),
	include_str!("scan_memory.rs"),
	include_str!("source_sign.rs"),
	source::RULE_TEXT,
];
const SIGN: u8 = 2;

pub trait ScanMemory {
	fn keep(&self, question: &ScanQuestion<'_>, answer: &[u8]);

	fn keep_each(&self, _question: &SourceQuestion<'_>, _answer_list: &[Option<Vec<u8>>]) {}

	fn recall(&self, question: &ScanQuestion<'_>) -> Option<Vec<u8>>;

	fn recall_each(&self, _question: &SourceQuestion<'_>) -> Vec<Option<Vec<u8>>> {
		Vec::new()
	}
}

#[derive(Clone, Copy, Debug)]
pub struct ScanQuestion<'question> {
	pub candidate_list: &'question [&'question Path],
	pub is_exact: bool,
	pub rule_text_list: &'static [&'static str],
	pub source_list: &'question [&'question Path],
}

#[derive(Clone, Copy, Debug)]
pub struct SourceQuestion<'question> {
	pub rule_text_list: &'static [&'static str],
	pub source_list: &'question [&'question Path],
}

pub(crate) fn answer(scan: &SourceScan) -> Vec<u8> {
	let mut byte_list = vec![FORMAT];
	for named in &scan.named_list {
		byte_list.push(if named.by_name { BY_NAME } else { BY_PATH });
		push_path(&mut byte_list, &named.source);
		push_path(&mut byte_list, &named.target);
	}
	for (source, sign) in &scan.sign_list {
		byte_list.push(SIGN);
		byte_list.extend([sign.hides_inclusion, sign.holds_example].map(u8::from));
		push_path(&mut byte_list, source);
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
	let mut rest = answer.strip_prefix(&[FORMAT])?;
	let mut found = SourceScan::default();
	while let Some((&kind, after)) = rest.split_first() {
		rest = if kind == SIGN {
			let (&[inclusion, example], after_flag) = after.split_first_chunk()?;
			let (source, end) = path(after_flag)?;
			found.sign_list.push((
				source.to_path_buf(),
				SourceSign {
					hides_inclusion: flag(inclusion)?,
					holds_example: flag(example)?,
				},
			));
			end
		} else {
			let (source, after_source) = path(after)?;
			let (target, end) = path(after_source)?;
			found.named_list.push(NamedPath {
				by_name: flag(kind)?,
				source: source.to_path_buf(),
				target: target.to_path_buf(),
			});
			end
		};
	}
	Some(found)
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

fn push_path(byte_list: &mut Vec<u8>, path: &Path) {
	byte_list.extend_from_slice(path.as_os_str().as_bytes());
	byte_list.push(FIELD_END);
}
