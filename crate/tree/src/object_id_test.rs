use proptest::collection::vec;
use proptest::prelude::any;
use proptest::proptest;

use crate::test_support::Repository;
use crate::{ObjectFormat, ObjectId};

const EMPTY_BLOB: &str = "e69de29bb2d1d6434b8b29ae775ad8c2e48c5391";

#[test]
fn only_40_or_64_hex_digits_are_an_id() {
	for size in [20, 32] {
		let hex = "a1".repeat(size);
		let id = ObjectId::parse(hex.as_bytes()).unwrap();
		assert_eq!(id.to_string(), hex);
		assert_eq!(format!("{id:?}"), hex);
		assert_eq!(id.as_bytes(), vec![0xa1; size]);
		assert_eq!(ObjectId::parse(hex.to_uppercase().as_bytes()), Some(id));
	}
	for length in [0, 2, 38, 39, 41, 42, 63, 65, 66, 128] {
		assert_eq!(ObjectId::parse("a".repeat(length).as_bytes()), None);
	}
	assert_eq!(ObjectId::parse("g".repeat(40).as_bytes()), None);
	assert_eq!(ObjectId::parse("+1".repeat(20).as_bytes()), None);
}

#[test]
fn only_an_id_of_zeros_is_zero() {
	for length in [40, 64] {
		assert!(
			ObjectId::parse("0".repeat(length).as_bytes())
				.unwrap()
				.is_zero()
		);
	}
	let last_digit_set = format!("{zeros}1", zeros = "0".repeat(39));
	assert!(
		!ObjectId::parse(last_digit_set.as_bytes())
			.unwrap()
			.is_zero()
	);
}

#[test]
fn format_follows_the_size() {
	for format in [ObjectFormat::Sha1, ObjectFormat::Sha256] {
		let id = ObjectId::of_blob(format, b"content");
		assert_eq!(id.format(), format);
		assert_eq!(id.as_bytes().len(), format.size());
	}
}

#[test]
fn empty_objects_have_the_ids_git_documents() {
	assert_eq!(
		ObjectId::of_blob(ObjectFormat::Sha1, b"").to_string(),
		EMPTY_BLOB
	);
	assert_eq!(
		ObjectId::of_empty_tree(ObjectFormat::Sha1).to_string(),
		"4b825dc642cb6eb9a060e54bf8d69288fbee4904"
	);
}

#[test]
fn blob_id_is_the_one_of_real_git() {
	for (name, format) in [
		("sha1", ObjectFormat::Sha1),
		("sha256", ObjectFormat::Sha256),
	] {
		let repository = Repository::with_format(name);
		repository.write("file", "some\ncontent\n");
		assert_eq!(
			repository.answer(&["hash-object", "file"]),
			ObjectId::of_blob(format, b"some\ncontent\n").to_string()
		);
	}
}

proptest! {
	#[test]
	fn printed_id_parses_back(content in vec(any::<u8>(), 0..64)) {
		for format in [ObjectFormat::Sha1, ObjectFormat::Sha256] {
			let id = ObjectId::of_blob(format, &content);
			assert_eq!(ObjectId::parse(id.to_string().as_bytes()), Some(id));
		}
	}
}
