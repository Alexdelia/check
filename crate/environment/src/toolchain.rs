use std::collections::BTreeMap;
use std::ffi::{OsStr, OsString};
use std::fs;
use std::io;
use std::os::unix::ffi::OsStrExt as _;
use std::os::unix::fs::MetadataExt as _;
use std::path::{Path, PathBuf};

use capture::{Call, Capture};
use lockfile::LockFile;
use once::{ContentHash, KeyEncoder, Store};

use crate::memo::Memo;

pub(crate) const ABSENT: &str = "absent toolchain ";
const COMPILER: &str = "rustc";
const DOMAIN: &str = "toolchain";
const LOCK_FILE: &str = "toolchain.lock";
const NO_DOWNLOAD: (&str, &str) = ("RUSTUP_AUTO_INSTALL", "0");
const PROXY: &str = "rustup";
const VERSION: u32 = 2;
const VERSION_ARGUMENT: &str = "-vV";
pub(crate) const WHOLE: &str = "toolchain ";

#[derive(Clone, Copy)]
pub(crate) struct Toolchain<'chain> {
	pub capture: &'chain dyn Capture,
	pub directory: &'chain Path,
	pub memo: Memo<'chain>,
	pub variable_map: &'chain BTreeMap<OsString, OsString>,
}

impl Toolchain<'_> {
	fn answer(&self, call: &Call) -> String {
		let _one_at_a_time = LockFile::exclusive(&toolchain_lock(self.memo.store)).ok();
		let now = self.memo.now;
		let Ok(captured) = self.capture.run(call) else {
			return format!("unknown at {now}");
		};
		if captured.passed() && !captured.stdout.is_empty() {
			return format!("{WHOLE}{hash}", hash = ContentHash::of(&captured.stdout));
		}
		absent_name(&captured.error_text()).map_or_else(
			|| format!("unknown at {now}"),
			|name| format!("{ABSENT}{name} at {now}"),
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

fn absent_name(text: &str) -> Option<&str> {
	let (_, rest) = text.split_once("toolchain '")?;
	let (name, end) = rest.split_once('\'')?;
	end.starts_with(" is not installed").then_some(name)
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

#[must_use]
pub fn toolchain_lock(store: &Store) -> PathBuf {
	store.root().with_file_name(LOCK_FILE)
}
