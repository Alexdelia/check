use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use crate::compiled_source::normal;

const CLIMB: &str = "..";
const CLIMB_LIST: [&str; 2] = ["/..", "../"];
const PACKAGE_VARIABLE: &str = "CARGO_MANIFEST_DIR";
const PARENT_LIST: [&str; 2] = [".parent()", ".pop()"];
const PLACEHOLDER: char = '{';
const PROJECT_LIST: [&str; 5] = [
	"MetadataCommand",
	"WORKSPACE_DIR",
	"WORKSPACE_ROOT",
	"locate-project",
	"show-toplevel",
];
const QUOTE: char = '"';
const UPWARD: &str = ".ancestors()";
const WALK_LIST: [&str; 5] = ["WalkBuilder", "WalkDir", "glob(", "read_dir", "walkdir"];
const WORKING_FOLDER: &str = "current_dir()";

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(crate) struct SourceMark {
	leaves: bool,
	looks_up: bool,
	named_set: BTreeSet<PathBuf>,
	walks: bool,
}

impl SourceMark {
	pub(crate) fn add(&mut self, text: &str, place: &SourcePlace<'_>) {
		let holds = |word: &str| text.contains(word);
		let has_parent = PARENT_LIST.into_iter().any(holds);
		let looks_up = holds(UPWARD);
		self.leaves |= PROJECT_LIST.into_iter().any(holds)
			|| (holds(PACKAGE_VARIABLE) && (has_parent || looks_up))
			|| place.is_left_by(text);
		self.looks_up |= looks_up || (has_parent && holds(WORKING_FOLDER));
		self.walks |= WALK_LIST.into_iter().any(holds);
		self.named_set.extend(
			place
				.document_list
				.iter()
				.filter(|document| {
					document
						.file_name()
						.is_none_or(|name| name.to_str().is_none_or(holds))
				})
				.cloned(),
		);
	}

	pub(crate) fn hands_out(&self, document: &Path) -> bool {
		self.leaves || self.named_set.contains(document)
	}

	pub(crate) fn reads(&self, document: &Path) -> bool {
		self.hands_out(document) || (self.walks && self.looks_up)
	}
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct SourcePlace<'run> {
	pub document_list: &'run [PathBuf],
	pub package: &'run Path,
	pub source: &'run Path,
}

impl SourcePlace<'_> {
	fn is_left_by(&self, text: &str) -> bool {
		text.lines()
			.filter(|line| line.contains(CLIMB))
			.flat_map(|line| line.split(QUOTE).skip(1).step_by(2))
			.filter(|literal| {
				*literal == CLIMB || CLIMB_LIST.iter().any(|climb| literal.contains(climb))
			})
			.any(|literal| self.leads_out(literal))
	}

	fn leads_out(&self, literal: &str) -> bool {
		let (known, is_cut) = literal
			.split_once(PLACEHOLDER)
			.map_or((literal, false), |(known, _)| (known, true));
		let inside = Path::new(known.trim_start_matches('/'));
		self.source
			.ancestors()
			.skip(1)
			.take_while(|folder| folder.starts_with(self.package))
			.chain([self.package])
			.map(|folder| normal(&folder.join(inside)))
			.any(|target| !target.starts_with(self.package) && (is_cut || is_folder(&target)))
	}
}

fn is_folder(path: &Path) -> bool {
	fs::metadata(path).is_ok_and(|metadata| metadata.is_dir())
}
