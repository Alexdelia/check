use std::iter::once;
use std::slice;

use toml::{Table, Value};

use super::check_name::check_name;
use super::file_choice::{file_choice, value_text};

const CHECK_KEY: &str = "check";
const COMPANION_TITLE: &str = "\n# to install beside these, without it they judge less:\n";
const LEFT_OUT_TITLE: &str = "\n# hooks that are not checked here:\n";
const LINE_WIDTH: usize = 80;
const OWN_KEY_LIST: [&str; 2] = ["command", "format"];
const PRESET_KEY: &str = "preset";
const SHELL_KEY: &str = "shell";
const VARIANT_KEY: &str = "variant";

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Draft {
	pub check_list: Vec<DraftCheck>,
	pub companion_list: Vec<Note>,
	pub exclude: Option<String>,
	pub is_unread: bool,
	pub left_out_list: Vec<Note>,
	pub missing_list: Vec<MissingCheck>,
	pub note_list: Vec<Note>,
	pub stand_in_list: Vec<String>,
	pub suggested_list: Vec<String>,
	pub uses_nix: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct DraftCheck {
	pub is_translated: bool,
	pub name: String,
	pub table: Table,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct MissingCheck {
	pub name: String,
	pub program_list: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Note {
	pub subject: String,
	pub text: String,
}

impl Draft {
	fn free_name(&self, wanted: &str) -> String {
		let base = check_name(wanted);
		let is_free = |name: &String| self.check_list.iter().all(|check| check.name != *name);
		once(base.clone())
			.chain(
				(2..=self.check_list.len().saturating_add(2))
					.map(|number| format!("{base}-{number}")),
			)
			.find(is_free)
			.unwrap_or(base)
	}

	pub(crate) fn leave_out(&mut self, subject: &str, cause: impl Into<String>) {
		let left_out = Note {
			subject: subject.to_owned(),
			text: cause.into(),
		};
		if !self.left_out_list.contains(&left_out) {
			self.left_out_list.push(left_out);
		}
	}

	pub(crate) fn miss(&mut self, name: &str, program_list: Vec<String>) {
		let missing = MissingCheck {
			name: name.to_owned(),
			program_list,
		};
		if !missing.program_list.is_empty() && !self.missing_list.contains(&missing) {
			self.missing_list.push(missing);
		}
	}

	pub(crate) fn need(&mut self, subject: &str, dependency_list: &[String]) {
		let companion = Note {
			subject: subject.to_owned(),
			text: dependency_list.join(", "),
		};
		if !self.companion_list.contains(&companion) {
			self.companion_list.push(companion);
		}
	}

	pub(crate) fn note(&mut self, subject: &str, text: impl Into<String>) {
		let note = Note {
			subject: subject.to_owned(),
			text: text.into(),
		};
		if !self.note_list.contains(&note) {
			self.note_list.push(note);
		}
	}

	pub(crate) fn put(&mut self, hook: &str, added: DraftCheck) {
		let Some(known) = self
			.check_list
			.iter_mut()
			.find(|known| known.name == added.name)
		else {
			self.check_list.push(added);
			return;
		};
		if !known.is_translated {
			known.is_translated = true;
			known.table.extend(added.table);
			return;
		}
		if known.table == added.table || known.takes_variant(&added) {
			return;
		}
		let mut table = added.table;
		if !OWN_KEY_LIST.iter().any(|key| table.contains_key(*key)) {
			let _: &mut Value = table
				.entry(PRESET_KEY)
				.or_insert_with(|| Value::from(added.name));
		}
		let name = self.free_name(hook);
		self.check_list.push(DraftCheck {
			is_translated: true,
			name,
			table,
		});
	}

	pub(crate) fn read(text: &str) -> Self {
		let table: Table = text.parse().unwrap_or_default();
		let plain = table
			.get(PRESET_KEY)
			.and_then(Value::as_array)
			.into_iter()
			.flatten()
			.filter_map(Value::as_str)
			.map(|name| DraftCheck {
				name: name.to_owned(),
				..DraftCheck::default()
			});
		let detailed = table
			.get(CHECK_KEY)
			.and_then(Value::as_table)
			.into_iter()
			.flatten()
			.map(|(name, keys)| DraftCheck {
				name: name.clone(),
				table: keys.as_table().cloned().unwrap_or_default(),
				..DraftCheck::default()
			});
		Self {
			check_list: plain.chain(detailed).collect(),
			uses_nix: table.contains_key(SHELL_KEY),
			..Self::default()
		}
	}

	pub(crate) fn remove(&mut self, name: &str) {
		self.check_list.retain(|check| check.name != name);
	}

	pub(crate) fn suggest_untranslated(&mut self) {
		let suggested_list = self
			.check_list
			.extract_if(.., |check| !check.is_translated)
			.map(|check| check.name);
		self.suggested_list.extend(suggested_list);
	}

	pub(crate) fn text(&self) -> String {
		let (plain, detailed): (Vec<&DraftCheck>, Vec<&DraftCheck>) = self
			.check_list
			.iter()
			.partition(|check| check.table.is_empty());
		let shell = if self.uses_nix {
			"\n[shell]\nnix = true\n"
		} else {
			""
		};
		let table_text: String = detailed.iter().map(|check| check.text()).collect();
		format!(
			"{list}{exclude}{shell}{table_text}{companion}{left_out}",
			companion = comment_text(COMPANION_TITLE, &self.companion_list),
			exclude = self.exclude.as_ref().map_or_default(|regex| {
				let choice = file_choice(&[], slice::from_ref(regex));
				format!("exclude = {text}\n", text = value_text(&choice))
			}),
			left_out = comment_text(LEFT_OUT_TITLE, &self.left_out_list),
			list = preset_text(&plain)
		)
	}
}

impl DraftCheck {
	pub(crate) fn key_text(&self) -> String {
		let line_list: Vec<String> = self
			.table
			.iter()
			.map(|(key, value)| format!("{key} = {text}\n", text = value_text(value)))
			.collect();
		line_list.concat()
	}

	pub(crate) fn of(name: &str) -> Self {
		Self {
			is_translated: true,
			name: name.to_owned(),
			table: Table::new(),
		}
	}

	pub(crate) fn set(&mut self, key: &str, value: impl Into<Value>) {
		drop(self.table.insert(key.to_owned(), value.into()));
	}

	fn takes_variant(&mut self, added: &Self) -> bool {
		let without = |table: &Table| {
			let mut rest = table.clone();
			drop(rest.remove(VARIANT_KEY));
			rest
		};
		if without(&self.table) != without(&added.table) {
			return false;
		}
		let (Some(Value::Array(known)), Some(Value::Array(given))) = (
			self.table.get_mut(VARIANT_KEY),
			added.table.get(VARIANT_KEY),
		) else {
			return false;
		};
		for variant in given {
			if !known.contains(variant) {
				known.push(variant.clone());
			}
		}
		true
	}

	pub(crate) fn text(&self) -> String {
		format!(
			"\n[check.{name}]\n{keys}",
			name = self.name,
			keys = self.key_text()
		)
	}

	pub(crate) fn with(mut self, key: &str, value: impl Into<Value>) -> Self {
		self.set(key, value);
		self
	}
}

impl Note {
	pub(crate) fn line(&self) -> String {
		format!(
			"{subject}: {text}",
			subject = self.subject,
			text = self.text
		)
		.replace(char::is_control, " ")
	}
}

fn comment_text(title: &str, note_list: &[Note]) -> String {
	if note_list.is_empty() {
		return String::new();
	}
	let line_list: Vec<String> = note_list.iter().map(Note::line).collect();
	format!("{title}# {list}\n", list = line_list.join("\n# "))
}

fn preset_text(plain: &[&DraftCheck]) -> String {
	let quoted: Vec<String> = plain
		.iter()
		.map(|check| format!("\"{name}\"", name = check.name))
		.collect();
	let line = format!("preset = [{list}]\n", list = quoted.join(", "));
	if line.len() <= LINE_WIDTH {
		return line;
	}
	format!("preset = [\n\t{list},\n]\n", list = quoted.join(",\n\t"))
}
