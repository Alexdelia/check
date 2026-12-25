use std::collections::BTreeMap;
use std::ffi::{OsStr, OsString};
use std::fs;
use std::io;
use std::os::unix::ffi::OsStrExt as _;
use std::os::unix::fs::MetadataExt as _;
use std::path::{Path, PathBuf};

use capture::{Call, Capture};
use once::{ContentHash, KeyEncoder};

use crate::memo::Memo;

const COMPILER: &str = "rustc";
const DOMAIN: &str = "toolchain";
const NO_DOWNLOAD: (&str, &str) = ("RUSTUP_AUTO_INSTALL", "0");
const PROXY: &str = "rustup";
const VERSION: u32 = 1;
const VERSION_ARGUMENT: &str = "-vV";

#[derive(Clone, Copy)]
pub(crate) struct Toolchain<'chain> {
	pub capture: &'chain dyn Capture,
	pub directory: &'chain Path,
	pub memo: Memo<'chain>,
	pub variable_map: &'chain BTreeMap<OsString, OsString>,
}

impl Toolchain<'_> {
	fn answer(&self, call: &Call) -> String {
		self.capture
			.run(call)
			.ok()
			.filter(|captured| captured.passed() && !captured.stdout.is_empty())
			.map_or_else(
				|| format!("unknown at {now}", now = self.memo.now),
				|captured| ContentHash::of(&captured.stdout).to_string(),
			)
	}

	pub(crate) fn text(&self, proxy: &Path, real: &Path) -> io::Result<String> {
		let compiler: PathBuf = [proxy, real]
			.map(|path| path.with_file_name(COMPILER))
			.into_iter()
			.find(|path| path.is_file())
			.unwrap_or_else(|| proxy.with_file_name(COMPILER));
		let variable_list: Vec<(&OsStr, &OsStr)> = self
			.variable_map
			.iter()
			.filter(|(name, _)| is_read_by_proxy(name))
			.map(|(name, value)| (name.as_os_str(), value.as_os_str()))
			.chain([(OsStr::new(NO_DOWNLOAD.0), OsStr::new(NO_DOWNLOAD.1))])
			.collect();
		let mut encoder = KeyEncoder::new(DOMAIN, VERSION);
		encoder.push_text(&self.memo.now.to_string());
		encoder.push_byte_list(self.directory.as_os_str().as_bytes());
		encoder.push_byte_list(compiler.as_os_str().as_bytes());
		for (name, value) in &variable_list {
			encoder.push_byte_list(name.as_bytes());
			encoder.push_byte_list(value.as_bytes());
		}
		let call = variable_list.into_iter().fold(
			Call::new(&compiler, self.directory)
				.argument(VERSION_ARGUMENT)
				.env_clear(),
			|call, (name, value)| call.env(name, value),
		);
		self.memo.kept(&encoder.key(), || Ok(self.answer(&call)))
	}
}

pub(crate) fn is_proxy(path: &Path, real: &Path) -> bool {
	let is_rustup = |file: &Path| file.file_name() == Some(OsStr::new(PROXY));
	!is_rustup(path) && (is_rustup(real) || is_same_file(real, &real.with_file_name(PROXY)))
}

fn is_read_by_proxy(name: &OsStr) -> bool {
	name == "CARGO_HOME" || name.as_bytes().starts_with(b"RUSTUP_")
}

fn is_same_file(one: &Path, other: &Path) -> bool {
	let file = |path: &Path| {
		fs::metadata(path)
			.ok()
			.map(|metadata| (metadata.dev(), metadata.ino()))
	};
	file(one).is_some_and(|found| file(other) == Some(found))
}
