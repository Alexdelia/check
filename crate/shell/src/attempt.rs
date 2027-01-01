use std::fs;
use std::io;
use std::os::unix::ffi::OsStrExt as _;
use std::path::PathBuf;

use lockfile::LockFile;
use serde::{Deserialize, Serialize};

use crate::build_failure::BuildFailure;
use crate::key_file::KeyFile;
use crate::literal::Literal;
use crate::{ShellError, ShellPlace, ShellRequest};

#[derive(Debug)]
pub(crate) struct Arrival<'request> {
	earlier_text: Option<Vec<u8>>,
	lock: Option<LockFile>,
	path: PathBuf,
	request: &'request ShellRequest<'request>,
}

#[derive(Debug)]
pub(crate) struct Turn<'request> {
	earlier_text: Option<Vec<u8>>,
	lock: LockFile,
	path: PathBuf,
	request: &'request ShellRequest<'request>,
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
	help: Option<Box<str>>,
	message: String,
	output: String,
	place: Option<ShellPlace>,
	root: Literal,
}

impl<'request> Arrival<'request> {
	pub(crate) fn new(request: &'request ShellRequest<'request>) -> io::Result<Self> {
		let path = KeyFile::of(request).lock();
		let lock = LockFile::try_exclusive(&path)?;
		let earlier_text = lock.is_none().then(|| fs::read(&path).unwrap_or_default());
		Ok(Self {
			earlier_text,
			lock,
			path,
			request,
		})
	}

	pub(crate) fn turn(self) -> io::Result<Turn<'request>> {
		let lock = self
			.lock
			.map_or_else(|| LockFile::exclusive(&self.path), Ok)?;
		Ok(Turn {
			earlier_text: self.earlier_text,
			lock,
			path: self.path,
			request: self.request,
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
		if self.earlier_text.as_ref()? == &text {
			return None;
		}
		match serde_json::from_slice(&text).ok()? {
			Attempt::Failed(failed) if failed.is_of(self.request) => Some(ShellError {
				help: failed.help,
				message: failed.message,
				output: failed.output,
				place: failed.place,
				..ShellError::default()
			}),
			Attempt::Failed(_) | Attempt::Running => None,
		}
	}
}

impl FailedAttempt {
	fn is_of(&self, request: &ShellRequest<'_>) -> bool {
		self.attribute.as_deref() == request.origin.attribute()
			&& self.root.as_ref() == request.root.as_os_str().as_bytes()
	}

	fn new(request: &ShellRequest<'_>, error: &ShellError) -> Self {
		Self {
			attribute: request.origin.attribute().map(str::to_owned),
			help: error.help.clone(),
			message: error.message.clone(),
			output: error.output.clone(),
			place: error.place.clone(),
			root: Literal::from(request.root.as_os_str().as_bytes()),
		}
	}
}
