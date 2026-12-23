use std::io;
use std::sync::{Mutex, PoisonError};

use jiff::Timestamp;
use once::{Key, Store};

static WORK: Mutex<()> = Mutex::new(());

#[derive(Clone, Copy)]
pub(crate) struct Memo<'memo> {
	pub now: Timestamp,
	pub store: &'memo Store,
}

impl Memo<'_> {
	pub(crate) fn kept(
		&self,
		key: &Key,
		work: impl FnOnce() -> io::Result<String>,
	) -> io::Result<String> {
		if let Some(text) = self.read(key) {
			return Ok(text);
		}
		let _worker = WORK.lock().unwrap_or_else(PoisonError::into_inner);
		if let Some(text) = self.read(key) {
			return Ok(text);
		}
		let text = work()?;
		let _: Option<()> = self.store.put_value(key, text.as_bytes()).ok();
		Ok(text)
	}

	fn read(&self, key: &Key) -> Option<String> {
		let byte_list = self.store.value(key, self.now).ok()??;
		String::from_utf8(byte_list).ok()
	}
}
