use std::env;
use std::fs;

use capture::{Call, Capture as _, System};
use tempfile::TempDir;

use crate::program::program_on_path;

pub(crate) struct Workshop {
	folder: TempDir,
}

impl Workshop {
	pub(crate) fn new() -> Self {
		Self {
			folder: TempDir::new().unwrap(),
		}
	}

	pub(crate) fn output(
		&self,
		file: &str,
		source: &str,
		program: &str,
		argument_list: &[&str],
	) -> Vec<u8> {
		fs::write(self.folder.path().join(file), source).unwrap();
		let call = Call::new(program_on_path(program), self.folder.path())
			.env_clear()
			.env("HOME", self.folder.path())
			.env("PATH", env::var_os("PATH").unwrap())
			.env("TMPDIR", self.folder.path())
			.argument_list([file, "-o", "output"])
			.argument_list(argument_list);
		let captured = System.run(&call).unwrap();
		assert!(captured.passed(), "{program} failed: {captured:?}");
		fs::read(self.folder.path().join("output")).unwrap()
	}
}
