use std::fs;

use once::ContentHash;
use trace::{Trace, listing_hash};
use tree::Stamp;

pub(crate) fn with_first_use(mut trace: Trace) -> Trace {
	for path in trace.access_map.keys() {
		if let Ok(own) = fs::symlink_metadata(path) {
			let _: Option<Stamp> = trace.first_own_map.insert(path.clone(), Stamp::of(&own));
		}
		if let Ok(followed) = fs::metadata(path) {
			let _: Option<Stamp> = trace
				.first_seen_map
				.insert(path.clone(), Stamp::of(&followed));
		}
		if let Ok(found) = listing_hash(path) {
			let _: Option<ContentHash> = trace.first_listing_map.insert(path.clone(), found);
		}
	}
	trace
}
