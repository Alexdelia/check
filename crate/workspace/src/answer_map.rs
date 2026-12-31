use std::collections::BTreeMap;

use tree::ObjectId;

const LENGTH_SIZE: usize = 8;
const MOST_OLDER: usize = 1000;

#[derive(Debug, Default, Eq, PartialEq)]
pub(crate) struct AnswerMap {
	answer_map: BTreeMap<Vec<u8>, Vec<u8>>,
}

impl AnswerMap {
	pub(crate) fn add_older(&mut self, older: Self) {
		let most = self
			.answer_map
			.len()
			.saturating_mul(2)
			.saturating_add(MOST_OLDER);
		for (id, answer) in older.answer_map {
			if self.answer_map.len() >= most {
				return;
			}
			let _: &mut Vec<u8> = self.answer_map.entry(id).or_insert(answer);
		}
	}

	pub(crate) fn byte_list(&self) -> Vec<u8> {
		let mut byte_list = Vec::new();
		for (id, answer) in &self.answer_map {
			push_field(&mut byte_list, id);
			push_field(&mut byte_list, answer);
		}
		byte_list
	}

	pub(crate) fn get(&self, id: &ObjectId) -> Option<&[u8]> {
		self.answer_map.get(id.as_bytes()).map(Vec::as_slice)
	}

	pub(crate) fn insert(&mut self, id: ObjectId, answer: Vec<u8>) {
		drop(self.answer_map.insert(id.as_bytes().to_vec(), answer));
	}

	pub(crate) fn parse(byte_list: &[u8]) -> Option<Self> {
		let mut found = Self::default();
		let mut rest = byte_list;
		while !rest.is_empty() {
			let (id, after) = field(rest)?;
			let (answer, end) = field(after)?;
			drop(found.answer_map.insert(id.to_vec(), answer.to_vec()));
			rest = end;
		}
		Some(found)
	}
}

fn field(byte_list: &[u8]) -> Option<(&[u8], &[u8])> {
	let (length, rest) = byte_list.split_first_chunk::<LENGTH_SIZE>()?;
	rest.split_at_checked(usize::try_from(u64::from_le_bytes(*length)).ok()?)
}

fn push_field(byte_list: &mut Vec<u8>, field: &[u8]) {
	byte_list.extend(u64::try_from(field.len()).unwrap_or_default().to_le_bytes());
	byte_list.extend(field);
}
