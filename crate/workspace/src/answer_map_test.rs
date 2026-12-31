use tree::{ObjectFormat, ObjectId};

use crate::answer_map::AnswerMap;

fn id(name: usize) -> ObjectId {
	ObjectId::of_blob(ObjectFormat::Sha1, name.to_string().as_bytes())
}

fn sample(range: impl Iterator<Item = usize>) -> AnswerMap {
	let mut answer_map = AnswerMap::default();
	for name in range {
		answer_map.insert(id(name), name.to_string().into_bytes());
	}
	answer_map
}

#[test]
fn stored_answers_are_read_again() {
	let answer_map = sample(0..3);
	let byte_list = answer_map.byte_list();
	assert_eq!(AnswerMap::parse(&byte_list), Some(answer_map));
	assert_eq!(AnswerMap::parse(byte_list.split_last().unwrap().1), None);
	assert_eq!(AnswerMap::parse(b""), Some(AnswerMap::default()));
}

#[test]
fn older_answers_stay_up_to_a_limit() {
	let mut answer_map = sample(0..2);
	answer_map.add_older(sample(1..5));
	assert_eq!(answer_map, sample(0..5));
	answer_map.add_older(sample(0..5000));
	assert_eq!(answer_map.get(&id(4)), Some(&b"4"[..]));
	assert!(answer_map.byte_list().len() < sample(0..2000).byte_list().len());
}
