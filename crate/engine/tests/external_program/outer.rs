use std::cell::RefCell;
use std::ffi::OsString;
use std::io;

use tempfile::TempDir;
use trace::{Journal, KEPT_FILE_COUNT, Supervised, Supervisor};

#[derive(Debug)]
pub(crate) struct Outer {
	_folder: TempDir,
	supervised_list: RefCell<Vec<Supervised>>,
	supervisor: Supervisor,
}

impl Outer {
	pub(crate) fn new() -> io::Result<Self> {
		let folder = TempDir::new()?;
		Ok(Self {
			supervised_list: RefCell::default(),
			supervisor: Supervisor::open(folder.path(), KEPT_FILE_COUNT)?,
			_folder: folder,
		})
	}

	pub(crate) fn word_list(&self) -> Vec<OsString> {
		let supervised = self.supervisor.expect(&Journal::default());
		let word_list = supervised.word_list().to_vec();
		self.supervised_list.borrow_mut().push(supervised);
		word_list
	}
}
