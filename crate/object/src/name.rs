use std::borrow::Cow;

use crate::legacy_path::legacy_path;
use crate::v0_path::v0_path;

const CRATE_MARK: &[u8] = b"Cs";
const LEGACY_HASH_MARK: &[u8] = b"17h";
const LEGACY_HASH_SIZE: usize = 20;
const LEGACY_PREFIX: &[u8] = b"_ZN";
const LONGEST_CRATE_HASH: usize = 11;
const SHORTEST_CRATE_HASH: usize = 8;
const SUFFIX_MARK: &[u8] = b".llvm.";
const V0_PREFIX: &[u8] = b"_R";

#[must_use]
pub fn is_mangled(name: &[u8]) -> bool {
	is_v0(name) || legacy_body(name).is_some()
}

fn is_v0(name: &[u8]) -> bool {
	name.strip_prefix(V0_PREFIX)
		.and_then(<[u8]>::first)
		.is_some_and(u8::is_ascii_uppercase)
}

fn legacy_body(name: &[u8]) -> Option<&[u8]> {
	let body = without_suffix(name)
		.strip_prefix(LEGACY_PREFIX)?
		.strip_suffix(b"E")?;
	let (path, hash) = body.split_at_checked(body.len().checked_sub(LEGACY_HASH_SIZE - 1)?)?;
	(hash.starts_with(LEGACY_HASH_MARK)
		&& hash
			.iter()
			.skip(LEGACY_HASH_MARK.len())
			.all(u8::is_ascii_hexdigit))
	.then_some(path)
}

fn position(name: &[u8], text: &[u8]) -> Option<usize> {
	name.windows(text.len()).position(|part| part == text)
}

#[must_use]
pub fn screen_path(name: &[u8]) -> Option<String> {
	if is_v0(name) {
		v0_path(without_suffix(name).strip_prefix(V0_PREFIX)?)
	} else {
		legacy_path(legacy_body(name)?)
	}
}

#[must_use]
pub fn without_crate_hash(name: &[u8]) -> Cow<'_, [u8]> {
	if let Some(body) = legacy_body(name) {
		return Cow::Borrowed(body);
	}
	let mut rest = without_suffix(name);
	if !is_v0(name) {
		return Cow::Borrowed(rest);
	}
	let mut found = Vec::with_capacity(rest.len());
	while let Some(at) = position(rest, CRATE_MARK) {
		let (before, mark) = rest.split_at(at);
		let after = mark.get(CRATE_MARK.len()..).unwrap_or(&[]);
		found.extend_from_slice(before);
		let size = after
			.iter()
			.take(LONGEST_CRATE_HASH)
			.take_while(|byte| byte.is_ascii_alphanumeric())
			.count();
		let tail = after.get(size..).unwrap_or(&[]);
		if size >= SHORTEST_CRATE_HASH
			&& let [b'_', digit, ..] = tail
			&& digit.is_ascii_digit()
		{
			found.push(b'C');
			rest = tail.get(1..).unwrap_or(&[]);
		} else {
			found.extend_from_slice(CRATE_MARK);
			rest = after;
		}
	}
	found.extend_from_slice(rest);
	Cow::Owned(found)
}

pub(crate) fn without_suffix(name: &[u8]) -> &[u8] {
	position(name, SUFFIX_MARK)
		.and_then(|at| name.get(..at))
		.unwrap_or(name)
}
