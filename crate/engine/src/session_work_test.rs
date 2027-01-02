use std::path::Path;

use capture::Call;

use crate::session_work::{is_silent_builder, tick_in};

const STAT: &str = "7 (a) b) S 1 7 7 0 -1 4194304 10 20 0 0 5 6 7 8 20 0 1 0 100 1 2";

#[test]
fn work_is_the_time_of_a_process_and_its_ended_children() {
	assert_eq!(tick_in(STAT, 7), Some(26));
	assert_eq!(tick_in(STAT, 8), None);
	assert_eq!(tick_in("broken", 7), None);
}

#[test]
fn only_a_build_may_work_without_a_word() {
	let call = |program: &str| Call::new(program, Path::new("/"));
	assert!(is_silent_builder("build", &call("cargo")));
	assert!(is_silent_builder("flake", &call("/nix/store/x/bin/nix")));
	assert!(!is_silent_builder("test", &call("cargo")));
	assert!(!is_silent_builder("a", &call("pytest")));
}
