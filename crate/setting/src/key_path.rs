use toml::de::{DeTable, DeValue};

const SEPARATOR: &str = ".";

struct Nearest {
	offset: usize,
	path: Option<String>,
	start: usize,
}

impl Nearest {
	fn offer(&mut self, start: usize, name_list: &[&str]) {
		if start <= self.offset && start >= self.start {
			self.start = start;
			self.path = Some(name_list.join(SEPARATOR));
		}
	}

	fn search(&mut self, table: &DeTable<'_>, parent_list: &[&str]) {
		for (key, value) in table {
			let name_list = [parent_list, &[key.get_ref()]].concat();
			self.offer(key.span().start, &name_list);
			if let DeValue::Table(inner) = value.get_ref() {
				self.search(inner, &name_list);
			} else {
				self.offer(value.span().start, &name_list);
			}
		}
	}
}

pub(crate) fn key_path(text: &str, offset: usize) -> Option<String> {
	let table = DeTable::parse(text).ok()?;
	let mut found = Nearest {
		offset,
		path: None,
		start: 0,
	};
	found.search(table.get_ref(), &[]);
	found.path
}
