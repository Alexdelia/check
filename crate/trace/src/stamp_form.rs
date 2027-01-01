use std::collections::BTreeMap;

use once::ContentHash;
use tree::Stamp;

use crate::known_content::KnownContent;

const HEADER: &[u8] = b"check stamp 1\n";
const LONGEST_NAME: usize = 0xFFFF;

pub(crate) fn read_form(byte_list: &[u8]) -> Option<BTreeMap<Vec<u8>, KnownContent>> {
	let rest = byte_list.strip_prefix(HEADER)?;
	let (sum, mut body) = rest.split_first_chunk::<32>()?;
	if ContentHash::of(body).to_string().as_bytes() != sum {
		return None;
	}
	let mut known_map = BTreeMap::new();
	let mut before: Vec<u8> = Vec::new();
	while !body.is_empty() {
		let shared = usize::from(u16::from_le_bytes(taken(&mut body)?));
		let length = usize::from(u16::from_le_bytes(taken(&mut body)?));
		let (end, rest_of_body) = body.split_at_checked(length)?;
		body = rest_of_body;
		let name = [before.get(..shared)?, end].concat();
		let known = read_content(&mut body)?;
		before.clone_from(&name);
		let _: Option<KnownContent> = known_map.insert(name, known);
	}
	Some(known_map)
}

fn read_content(body: &mut &[u8]) -> Option<KnownContent> {
	let content = u128::from_le_bytes(taken(body)?);
	let day = u32::from_le_bytes(taken(body)?);
	let mut number_list = [0; Stamp::NUMBER_COUNT];
	for number in &mut number_list {
		*number = u64::from_le_bytes(taken(body)?);
	}
	Some(KnownContent {
		content,
		day,
		stamp: Stamp::of_number_list(number_list)?,
	})
}

fn shared_length(one: &[u8], other: &[u8]) -> usize {
	one.iter()
		.zip(other)
		.take_while(|(left, right)| left == right)
		.count()
}

fn taken<const COUNT: usize>(body: &mut &[u8]) -> Option<[u8; COUNT]> {
	let (chunk, rest) = body.split_first_chunk::<COUNT>()?;
	*body = rest;
	Some(*chunk)
}

pub(crate) fn written_form(known_map: &BTreeMap<&[u8], &KnownContent>) -> Vec<u8> {
	let mut body = Vec::new();
	let mut before: &[u8] = &[];
	for (name, known) in known_map {
		if name.len() > LONGEST_NAME {
			continue;
		}
		let shared = shared_length(before, name);
		let end = name.get(shared..).unwrap_or_default();
		for length in [shared, end.len()] {
			body.extend(u16::try_from(length).unwrap_or_default().to_le_bytes());
		}
		body.extend_from_slice(end);
		body.extend(known.content.to_le_bytes());
		body.extend(known.day.to_le_bytes());
		for number in known.stamp.number_list() {
			body.extend(number.to_le_bytes());
		}
		before = name;
	}
	let sum = ContentHash::of(&body).to_string();
	[HEADER, sum.as_bytes(), &body].concat()
}
