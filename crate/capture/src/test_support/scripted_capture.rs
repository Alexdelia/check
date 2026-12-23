use std::io::{self, ErrorKind};
use std::sync::{Mutex, PoisonError};

use crate::{Call, Capture, Captured};

#[derive(Debug, Default)]
pub struct ScriptedCapture {
	answer_list: Vec<ScriptedAnswer>,
	call_list: Mutex<Vec<Call>>,
}

#[derive(Debug)]
struct ScriptedAnswer {
	argv: Vec<String>,
	result: Result<Captured, ErrorKind>,
}

impl ScriptedCapture {
	#[must_use]
	pub fn answer(self, argv: &[&str], captured: Captured) -> Self {
		self.answered(argv, Ok(captured))
	}

	fn answered(mut self, argv: &[&str], result: Result<Captured, ErrorKind>) -> Self {
		self.answer_list.push(ScriptedAnswer {
			argv: argv.iter().map(|argument| (*argument).to_owned()).collect(),
			result,
		});
		self
	}

	#[must_use]
	pub fn call_list(&self) -> Vec<Call> {
		self.call_list
			.lock()
			.unwrap_or_else(PoisonError::into_inner)
			.clone()
	}

	#[must_use]
	pub fn code(self, argv: &[&str], code: i32, stderr: &str) -> Self {
		self.answer(
			argv,
			Captured {
				code: Some(code),
				stderr: stderr.as_bytes().to_vec(),
				stdout: Vec::new(),
			},
		)
	}

	#[must_use]
	pub fn failure(self, argv: &[&str], kind: ErrorKind) -> Self {
		self.answered(argv, Err(kind))
	}

	#[must_use]
	pub fn stdout(self, argv: &[&str], stdout: &str) -> Self {
		self.answer(
			argv,
			Captured {
				code: Some(0),
				stderr: Vec::new(),
				stdout: stdout.as_bytes().to_vec(),
			},
		)
	}
}

impl Capture for ScriptedCapture {
	fn run(&self, call: &Call) -> io::Result<Captured> {
		self.call_list
			.lock()
			.unwrap_or_else(PoisonError::into_inner)
			.push(call.clone());
		let argv: Vec<String> = call
			.argv()
			.into_iter()
			.map(|argument| argument.to_string_lossy().into_owned())
			.collect();
		self.answer_list
			.iter()
			.find(|answer| answer.argv == argv)
			.map_or_else(
				|| {
					Err(io::Error::new(
						ErrorKind::NotFound,
						format!("no scripted answer for {argv:?}"),
					))
				},
				|answer| answer.result.clone().map_err(io::Error::from),
			)
	}
}
