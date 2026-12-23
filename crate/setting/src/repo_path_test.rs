use std::path::Path;

use crate::repo_path::{repo_or_absolute_path, repo_path};

#[test]
fn inside_the_repo() {
	assert_eq!(repo_path("a/b.toml").unwrap(), Path::new("a/b.toml"));
	assert_eq!(repo_path("./a/./b").unwrap(), Path::new("a/b"));
	assert_eq!(repo_path(".").unwrap(), Path::new(""));
}

#[test]
fn outside_of_the_repo() {
	for text in ["", "/a", "../a", "a/../../b"] {
		assert!(repo_path(text).is_err(), "{text}");
	}
}

#[test]
fn absolute_path_is_allowed_on_request() {
	assert_eq!(
		repo_or_absolute_path("/store/a.toml").unwrap(),
		Path::new("/store/a.toml")
	);
	assert_eq!(repo_or_absolute_path("./a").unwrap(), Path::new("a"));
	assert!(
		repo_or_absolute_path("../a")
			.unwrap_err()
			.contains("absolute path")
	);
}
