use std::error::Error;
use std::fmt::{self, Display, Formatter};
use std::io;
use std::path::PathBuf;

use verdict::VerdictStore;

#[derive(Debug)]
pub(crate) struct UnreadStore {
	cause: io::Error,
	place: PathBuf,
}

impl UnreadStore {
	pub(crate) fn error(store: &VerdictStore, cause: io::Error) -> io::Error {
		io::Error::new(
			cause.kind(),
			Self {
				cause,
				place: store.store().root().to_path_buf(),
			},
		)
	}

	pub(crate) fn warning(error: &io::Error) -> Option<String> {
		error
			.get_ref()?
			.downcast_ref::<Self>()
			.map(|unread| format!("{unread}, everything runs"))
	}
}

impl Display for UnreadStore {
	fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
		write!(
			f,
			"cannot read the cache {place}: {cause}",
			cause = self.cause,
			place = self.place.display()
		)
	}
}

impl Error for UnreadStore {}
