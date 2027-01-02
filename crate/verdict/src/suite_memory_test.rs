use std::sync::Arc;

use clock::ManualClock;
use jiff::Timestamp;
use once::{KeyEncoder, Store};
use tempfile::TempDir;

use crate::{StoredSuiteMemory, SuiteMemory};

const NOW: Timestamp = Timestamp::constant(1_700_000_000, 0);

#[test]
fn value_of_a_suite_is_changed_in_place_and_read_back() {
	let folder = TempDir::new().unwrap();
	let store = Store::open_with_clock(folder.path(), Arc::new(ManualClock::at(NOW)));
	let memory: &dyn SuiteMemory = &StoredSuiteMemory { now: NOW, store };
	let name = KeyEncoder::new("suite", 1).key();
	let longer = |known: Option<&[u8]>| [known.unwrap_or_default(), b"x"].concat();
	assert_eq!(memory.value(&name).unwrap(), None);
	memory.change(&name, &longer).unwrap();
	memory.change(&name, &longer).unwrap();

	assert_eq!(memory.value(&name).unwrap().as_deref(), Some(&b"xx"[..]));
}
