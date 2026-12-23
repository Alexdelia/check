use std::fs;
use std::io;
use std::os::unix::ffi::OsStrExt as _;
use std::path::PathBuf;

use lockfile::LockFile;
use serde::{Deserialize, Serialize};

use crate::build_failure::BuildFailure;
use crate::key_file::KeyFile;
use crate::literal::Literal;
use crate::{ShellError, ShellRequest};

#[derive(Debug)]
pub(crate) struct Arrival<'request> {
	lock: Option<LockFile>,
	path: PathBuf,
	request: &'request ShellRequest<'request>,
	text_at_arrival: Option<Vec<u8>>,
}

#[derive(Debug)]
pub(crate) struct Turn<'request> {
	lock: LockFile,
	path: PathBuf,
	request: &'request ShellRequest<'request>,
	text_at_arrival: Option<Vec<u8>>,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
enum Attempt {
	Failed(FailedAttempt),
	Running,
}

#[derive(Debug, Deserialize, Serialize)]
struct FailedAttempt {
	attribute: Option<String>,
	message: String,
	output: String,
	root: Literal,
}

impl<'request> Arrival<'request> {
	pub(crate) fn new(request: &'request ShellRequest<'request>) -> io::Result<Self> {
		let path = KeyFile::of(request).lock();
		let lock = LockFile::try_exclusive(&path)?;
		let text_at_arrival = lock.is_none().then(|| fs::read(&path).unwrap_or_default());
		Ok(Self {
			lock,
			path,
			request,
			text_at_arrival,
		})
	}

	pub(crate) fn turn(self) -> io::Result<Turn<'request>> {
		let lock = self
			.lock
			.map_or_else(|| LockFile::exclusive(&self.path), Ok)?;
		Ok(Turn {
			lock,
			path: self.path,
			request: self.request,
			text_at_arrival: self.text_at_arrival,
		})
	}
}

impl Turn<'_> {
	pub(crate) fn begin(&self) {
		self.record(Some(&Attempt::Running));
	}

	pub(crate) fn end(self, failure: Option<&BuildFailure>) {
		let shared = failure
			.filter(|failed| failed.is_of_definition)
			.map(|failed| Attempt::Failed(FailedAttempt::new(self.request, &failed.error)));
		self.record(shared.as_ref());
		let is_forgotten = failure.is_some() && shared.is_none();
		drop(self.lock);
		if is_forgotten {
			let _: Option<bool> = LockFile::remove_if_free(&self.path).ok();
		}
	}

	fn record(&self, attempt: Option<&Attempt>) {
		let text = attempt.map_or_else(Vec::new, |found| {
			serde_json::to_vec(found).unwrap_or_default()
		});
		let _: Option<()> = self.lock.rewrite(&text).ok();
	}

	pub(crate) fn shared_failure(&self) -> Option<ShellError> {
		let text = fs::read(&self.path).ok()?;
		if self.text_at_arrival.as_ref()? == &text {
			return None;
		}
		match serde_json::from_slice(&text).ok()? {
			Attempt::Failed(failed) if failed.is_of(self.request) => Some(ShellError {
				message: failed.message,
				output: failed.output,
				place: None,
			}),
			Attempt::Failed(_) | Attempt::Running => None,
		}
	}
}

impl FailedAttempt {
	fn is_of(&self, request: &ShellRequest<'_>) -> bool {
		self.attribute.as_deref() == request.attribute
			&& self.root.as_ref() == request.root.as_os_str().as_bytes()
	}

	fn new(request: &ShellRequest<'_>, error: &ShellError) -> Self {
		Self {
			attribute: request.attribute.map(str::to_owned),
			message: error.message.clone(),
			output: error.output.clone(),
			root: Literal::from(request.root.as_os_str().as_bytes()),
		}
	}
}
