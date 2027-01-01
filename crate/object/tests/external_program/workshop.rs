use std::env;
use std::fs;
use std::path::PathBuf;

use capture::{Call, Capture as _, System};
use tempfile::TempDir;

use crate::program::program_on_path;

pub(crate) struct Workshop {
	folder: TempDir,
}

impl Workshop {
	pub(crate) fn lld_folder(&self) -> String {
		let call = Call::new(program_on_path("rustc"), self.folder.path())
			.argument_list(["--print", "target-libdir"]);
		let captured = System.run(&call).unwrap();
		let folder = PathBuf::from(captured.text()).with_file_name("bin");
		format!("-B{folder}", folder = folder.join("gcc-ld").display())
	}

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

	pub(crate) fn path(&self, name: &str) -> PathBuf {
		self.folder.path().join(name)
	}

	pub(crate) fn write(&self, name: &str, content: &[u8]) {
		fs::write(self.path(name), content).unwrap();
	}
}
