use crate::test_support::stated_report;
use crate::{FileState, Policy};

fn told(content: &str, is_executable: bool, shebang: bool) -> bool {
	let state = FileState {
		is_executable,
		..FileState::default()
	};
	!stated_report(&Policy::Executable { shebang }, "a", content, &state).is_empty()
}

#[test]
fn an_executable_text_names_its_program() {
	assert!(!told("#!/bin/sh\n", true, false));
	assert!(told("echo a\n", true, false));
	assert!(told("", true, false));
	assert!(told("#![allow(a)]\n", true, false));
	assert!(!told("echo a\n", false, false));
}

#[test]
fn a_named_program_needs_the_bit_only_when_asked() {
	assert!(!told("#!/bin/sh\n", false, false));
	assert!(told("#!/bin/sh\n", false, true));
	assert!(!told("#!/bin/sh\n", true, true));
	assert!(!told("#![allow(a)]\n", false, true));
	assert!(!told("a\n#!/bin/sh\n", false, true));
}
