use clock::{Clock as _, SystemClock};
use once::{KeyEncoder, Store};
use tempfile::TempDir;
use verdict::VerdictStore;

use crate::watch_memory::{forget_unwatchable, keep_unwatchable, unwatchable};

#[test]
fn cause_is_kept_for_1_check_until_it_is_forgotten() {
	let folder = TempDir::new().unwrap();
	let store = VerdictStore::new(Store::open(folder.path()));
	let now = SystemClock::start().now();
	let [one, other] = ["one", "other"].map(|name| KeyEncoder::new(name, 1).key());

	forget_unwatchable(&store, &one, now).unwrap();
	assert_eq!(unwatchable(&store, &one, now).unwrap(), None);
	keep_unwatchable(&store, &one, "it traces another program").unwrap();
	assert_eq!(
		unwatchable(&store, &one, now).unwrap().as_deref(),
		Some("it traces another program")
	);
	assert_eq!(unwatchable(&store, &other, now).unwrap(), None);
	forget_unwatchable(&store, &one, now).unwrap();
	assert_eq!(unwatchable(&store, &one, now).unwrap(), None);
}
