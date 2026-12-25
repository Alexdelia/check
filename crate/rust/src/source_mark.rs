use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use source::Code;

use crate::foreign_variable::ForeignVariable;

const CLIMB: &str = "../";

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(crate) struct SourceMark {
	leaves: bool,
	named_set: BTreeSet<PathBuf>,
	reads_file: bool,
}

impl SourceMark {
	pub(crate) fn add(
		&mut self,
		text: &str,
		variable: &ForeignVariable,
		document_list: &[PathBuf],
	) {
		let code = Code::of(text);
		self.leaves |= code.leaves() || variable.is_read(&code.variable_read());
		self.reads_file |= code.file_access().any();
		self.named_set.extend(
			document_list
				.iter()
				.filter(|document| {
					document.file_name().is_none_or(|name| {
						name.to_str().is_none_or(|known| {
							text.contains(known)
								|| code.literal_list().any(|literal| literal.contains(known))
						})
					})
				})
				.cloned(),
		);
	}

	pub(crate) fn add_data(&mut self, text: &str, root: &Path) {
		self.leaves |= text.contains(CLIMB)
			|| root
				.to_str()
				.is_none_or(|known| known != "/" && text.contains(known));
	}

	pub(crate) fn add_link(&mut self, target: &Path, document_list: &[PathBuf]) {
		self.named_set.extend(
			document_list
				.iter()
				.filter(|document| document.starts_with(target))
				.cloned(),
		);
	}

	pub(crate) const fn leave(&mut self) {
		self.leaves = true;
	}

	pub(crate) const fn may_be_led_out_by_data(&self) -> bool {
		self.reads_file && !self.leaves
	}

	pub(crate) fn reads(&self, document: &Path) -> bool {
		self.leaves || self.named_set.contains(document)
	}
}
