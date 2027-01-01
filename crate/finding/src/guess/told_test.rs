use std::collections::HashMap;

const PANIC_START: &str = "thread '";

#[derive(Debug, Default)]
pub(crate) struct ToldTest(HashMap<String, usize>);

impl ToldTest {
	pub(crate) fn add(&mut self, title: &str) {
		let name = title.rsplit(' ').next().unwrap_or(title);
		self.count(title);
		if name != title {
			self.count(name);
		}
	}

	pub(crate) fn add_panic(&mut self, message: &str) {
		let name = message
			.strip_prefix(PANIC_START)
			.and_then(|rest| rest.split_once('\''))
			.map(|(name, _)| name);
		if let Some(known) = name {
			self.count(known);
		}
	}

	fn count(&mut self, name: &str) {
		let count = self.0.entry(name.to_owned()).or_default();
		*count = count.saturating_add(1);
	}

	pub(crate) fn has(&self, name: &str) -> bool {
		self.0.contains_key(name)
	}

	pub(crate) fn take(&mut self, name: &str) -> bool {
		let Some(count) = self.0.get_mut(name).filter(|count| **count > 0) else {
			return false;
		};
		*count = count.saturating_sub(1);
		true
	}
}
