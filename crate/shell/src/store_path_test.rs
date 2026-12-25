use std::ffi::OsStr;
use std::path::Path;

use crate::store_path::{STORE, is_present, store_path_list};

const NOTHING: [&str; 0] = [];

fn found(value: &str) -> Vec<String> {
	store_path_list(OsStr::new(value), Path::new(STORE))
}

#[test]
fn store_paths_are_found_anywhere_in_a_value() {
	assert_eq!(
		found("-isystem /nix/store/abc-gcc-16.2/include -L/nix/store/def-x/lib:/usr/lib"),
		["/nix/store/abc-gcc-16.2", "/nix/store/def-x"]
	);
	assert_eq!(found("/nix/store"), NOTHING);
	assert_eq!(found("/nix/store/"), NOTHING);
	assert_eq!(found(""), NOTHING);
}

#[test]
fn missing_path_is_not_present() {
	assert!(is_present("/"));
	assert!(!is_present("/nix/store/no-such-path-here"));
}
