use std::ffi::OsStr;
use std::fs;
use std::io;
use std::path::PathBuf;
use std::sync::{Mutex, PoisonError};

use capture::{Call, Capture, Captured};

pub(crate) struct FakeNix<'test> {
	pub call_list: Mutex<Vec<Call>>,
	pub code: Option<i32>,
	pub during: Box<dyn Fn() + Sync + 'test>,
	pub environment: Option<String>,
	pub error: &'static str,
	pub starts_shell: bool,
}

impl FakeNix<'_> {
	pub(crate) fn call_list(&self) -> Vec<Call> {
		self.call_list.lock().unwrap().clone()
	}

	pub(crate) fn failing(code: i32, error: &'static str) -> Self {
		Self {
			code: Some(code),
			error,
			starts_shell: false,
			..Self::printing(None)
		}
	}

	pub(crate) fn printing(environment: Option<String>) -> Self {
		Self {
			call_list: Mutex::default(),
			code: Some(0_i32),
			during: Box::new(|| {}),
			environment,
			error: "warning: Git tree is dirty",
			starts_shell: true,
		}
	}
}

impl Capture for FakeNix<'_> {
	fn run(&self, call: &Call) -> io::Result<Captured> {
		self.call_list
			.lock()
			.unwrap_or_else(PoisonError::into_inner)
			.push(call.clone());
		let argv: Vec<PathBuf> = call.argv().into_iter().map(PathBuf::from).collect();
		fs::write(&argv[2], "hook noise\n")?;
		fs::write(&argv[3], self.error)?;
		if self.starts_shell {
			for profile in argv
				.iter()
				.filter(|argument| argument.extension() == Some(OsStr::new("profile")))
			{
				fs::write(profile, "")?;
				fs::write(profile.with_extension("profile-1-link"), "")?;
			}
		}
		if let Some(text) = &self.environment {
			let file = argv.last().unwrap();
			let work = file.parent().unwrap().to_str().unwrap();
			let temporary = temporary_folder(call);
			let filled = text.replace("WORK", work).replace("TEMPORARY", &temporary);
			fs::write(file, filled)?;
			fs::remove_file(file)?;
		}
		(self.during)();
		Ok(Captured {
			code: self.code,
			..Captured::default()
		})
	}
}

fn temporary_folder(call: &Call) -> String {
	call.env_list()
		.iter()
		.find(|entry| entry.name == "TMPDIR")
		.and_then(|entry| entry.value.as_ref()?.to_str())
		.unwrap_or_default()
		.to_owned()
}
