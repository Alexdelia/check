use std::path::Path;

use launcher::Place;

use crate::byte_path::path_buf;
use crate::test_call::TestCall;
use crate::watch::caller::Caller;
use crate::watch::finding::Finding;
use crate::watch::target::Target;

const ADDED_OPTION: &[u8] = b"PYTEST_ADDOPTS=";
const MOST_WORDS: u64 = 4096;
const STARTER_LIST: [&str; 6] = ["bats", "coverage", "py.test", "pypy", "pytest", "python"];

pub(crate) fn tell_test_call(caller: &mut Caller<'_>, program: &Target, place: Place) {
	if !may_start_a_test(&path_buf(program.name())) {
		return;
	}
	let word_list = text_list(caller, caller.argument(place.path.saturating_add(1)));
	let added_option = text_list(caller, caller.argument(place.path.saturating_add(2)))
		.iter()
		.find_map(|entry| entry.strip_prefix(ADDED_OPTION).map(text));
	caller.tell(Finding::TestCall(TestCall {
		added_option,
		word_list: word_list.iter().map(|word| text(word)).collect(),
	}));
}

fn may_start_a_test(program: &Path) -> bool {
	program.file_name().is_some_and(|name| {
		STARTER_LIST
			.iter()
			.any(|starter| name.as_encoded_bytes().starts_with(starter.as_bytes()))
	})
}

fn text(byte_list: &[u8]) -> String {
	String::from_utf8_lossy(byte_list).into_owned()
}

fn text_list(caller: &mut Caller<'_>, list: u64) -> Vec<Vec<u8>> {
	let size = if caller.is_short { 4 } else { 8 };
	let mut found = Vec::new();
	for at in 0..MOST_WORDS {
		let address = caller
			.word(list.saturating_add(at.saturating_mul(size)))
			.unwrap_or_default();
		if list == 0 || address == 0 {
			break;
		}
		if let Ok(Some(word)) = caller.memory.text(caller.thread, address) {
			found.push(word);
		}
	}
	found
}
