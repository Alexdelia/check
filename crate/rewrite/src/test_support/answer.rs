use std::fs;
use std::path::PathBuf;

use capture::{Call, Captured, StepEnd};

pub(crate) fn copy_list(call: &Call) -> Vec<PathBuf> {
	call.argv()
		.into_iter()
		.skip(1)
		.filter(|name| !name.as_encoded_bytes().starts_with(b"--"))
		.map(|name| call.directory().join(name))
		.collect()
}

pub(crate) fn exit(code: i32, stderr: &str) -> StepEnd {
	StepEnd::Ran(Captured {
		code: Some(code),
		stderr: stderr.as_bytes().to_vec(),
		stdout: Vec::new(),
	})
}

pub(crate) fn killed() -> StepEnd {
	StepEnd::Ran(Captured {
		code: None,
		stderr: b"about to die".to_vec(),
		stdout: Vec::new(),
	})
}

pub(crate) fn printed(stdout: impl Into<Vec<u8>>) -> StepEnd {
	StepEnd::Ran(Captured {
		code: Some(0),
		stderr: Vec::new(),
		stdout: stdout.into(),
	})
}

pub(crate) fn rewritten(call: &Call, change: impl Fn(&[u8]) -> Vec<u8>) -> StepEnd {
	for place in copy_list(call) {
		let content = fs::read(&place).unwrap();
		fs::write(&place, change(&content)).unwrap();
	}
	exit(0, "")
}
