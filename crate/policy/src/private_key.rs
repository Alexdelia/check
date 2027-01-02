use crate::byte_search::byte_position_list;
use crate::locator::Locator;
use crate::violation::Violation;

const BEGIN: &[u8] = b"BEGIN ";
const DASH_LIST: &[u8] = b"----";
const KEY_NAME: &[u8] = b"PRIVATE KEY";
const PGP_SUFFIX: &[u8] = b" BLOCK";
const OPENVPN: &[u8] = b"-----BEGIN OpenVPN Static key V";
const PUTTY: &[u8] = b"PuTTY-User-Key-File-";

pub(crate) fn judge(content: &[u8]) -> Vec<Violation> {
	let mut locator = Locator::new(content);
	byte_position_list(content, b'V')
		.filter_map(|offset| openvpn_start(content, offset))
		.chain(byte_position_list(content, b'P').filter_map(|offset| header_start(content, offset)))
		.map(|start| Violation::at(locator.locate(start), "private key"))
		.collect()
}

fn header_start(content: &[u8], offset: usize) -> Option<usize> {
	let (before, rest) = content.split_at_checked(offset)?;
	if let Some(version) = rest.strip_prefix(PUTTY) {
		return version.first()?.is_ascii_digit().then_some(offset);
	}
	let after = rest.strip_prefix(KEY_NAME)?;
	let closing = after.strip_prefix(PGP_SUFFIX).unwrap_or(after);
	closing
		.strip_prefix(b" ")
		.unwrap_or(closing)
		.starts_with(DASH_LIST)
		.then(|| begin_start(before))?
}

fn begin_start(before: &[u8]) -> Option<usize> {
	let kind_start = before
		.iter()
		.rposition(|byte| !matches!(byte, b'A'..=b'Z' | b'0'..=b'9' | b' '))
		.map_or(0, |last| last.saturating_add(1));
	let (dash_list, label) = before.split_at_checked(kind_start)?;
	if !label.trim_ascii_start().starts_with(BEGIN) || !dash_list.ends_with(DASH_LIST) {
		return None;
	}
	Some(
		dash_list
			.iter()
			.rposition(|byte| *byte != b'-')
			.map_or(0, |last| last.saturating_add(1)),
	)
}

fn openvpn_start(content: &[u8], offset: usize) -> Option<usize> {
	content
		.get(..offset.saturating_add(1))?
		.strip_suffix(OPENVPN)
		.map(<[u8]>::len)
}
