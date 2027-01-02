use std::path::Path;

use crate::marked_folder::{REPORT_OF_COVERAGE, TEST_CACHE, TYPE_CACHE};
use crate::type_cache::type_cache_around;

#[must_use]
pub fn is_cache_state(path: &Path) -> bool {
	type_cache_around(path).is_some()
		|| [REPORT_OF_COVERAGE, TEST_CACHE, TYPE_CACHE]
			.iter()
			.any(|known| known.holds(path))
}
