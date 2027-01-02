use std::path::Path;

use crate::test_support::Sandbox;
use crate::{is_type_cache, type_cache_around};

const TAG: &str = "Signature: 8a477f597d28d172789f06886806bc55\n# This file is a cache directory tag automatically created by mypy.\n";

#[test]
fn cache_of_mypy_is_known_by_its_mark_and_its_shape() {
	let sandbox = Sandbox::new();
	sandbox.write("own/CACHEDIR.TAG", TAG);
	sandbox.write(
		"other/CACHEDIR.TAG",
		"Signature: 8a477f597d28d172789f06886806bc55\n",
	);
	let around = |name: &str| type_cache_around(&sandbox.path(name)).map(Path::to_path_buf);
	for name in [
		"own/3.13",
		"own/3.13/cache.0.db",
		"own/3.13/cache.0.db-shm",
		"own/3.13/a/b.meta.json",
		"own/CACHEDIR.TAG",
		"own/.gitignore",
	] {
		assert_eq!(around(name), Some(sandbox.path("own")), "{name}");
	}
	for name in [
		"own/a.py",
		"own/3.x/a",
		"own/313/a",
		"other/3.13/cache.db",
		"3.13/a",
	] {
		assert_eq!(around(name), None, "{name}");
	}
	assert!(is_type_cache(&sandbox.path("own")));
	assert!(!is_type_cache(&sandbox.path("other")));
}
