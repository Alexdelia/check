use std::collections::BTreeSet;
use std::fmt::{self, Debug, Formatter};
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock, PoisonError, RwLock};

use crate::regex_search::RegexSearch;

const HASTY_STEP_LIMIT: usize = 2_000;
const PATIENT_PATH_LIMIT: usize = 10;
const STEP_LIMIT: usize = 100_000;

#[derive(Clone)]
pub struct PathRegex {
	place: Arc<str>,
	program: Arc<Program>,
}

struct Program {
	given_up: OnceLock<RwLock<BTreeSet<PathBuf>>>,
	hasty: RegexSearch,
	patient: RegexSearch,
	text: String,
}

impl PathRegex {
	pub(crate) fn at(self, place: &str) -> Self {
		Self {
			place: Arc::from(place),
			..self
		}
	}

	#[must_use]
	pub fn finds(&self, path: &Path) -> Option<bool> {
		let program = &self.program;
		let found = program.search(path)?.finds(&program.text, path);
		if found.is_none() {
			program.give_up(path);
		}
		found
	}

	pub(crate) fn gave_up(&self, path: &Path) -> bool {
		self.program.given_up.get().is_some_and(|path_set| {
			path_set
				.read()
				.unwrap_or_else(PoisonError::into_inner)
				.contains(path)
		})
	}

	pub fn read(text: &str) -> Result<Self, String> {
		Ok(Self {
			place: Arc::default(),
			program: Arc::new(Program {
				given_up: OnceLock::new(),
				hasty: RegexSearch::of(HASTY_STEP_LIMIT),
				patient: RegexSearch::read(text, STEP_LIMIT)?,
				text: text.to_owned(),
			}),
		})
	}

	#[must_use]
	pub fn text(&self) -> &str {
		&self.program.text
	}

	#[must_use]
	pub fn warning(&self) -> Option<String> {
		let path = self.program.first_given_up()?;
		Some(format!(
			"{place}: regex takes too long on '{path}': such a file is judged and never repaired, write the regex simpler",
			path = path.display(),
			place = self.place
		))
	}
}

impl Debug for PathRegex {
	fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
		f.debug_tuple("PathRegex").field(&self.text()).finish()
	}
}

impl Eq for PathRegex {}

impl PartialEq for PathRegex {
	fn eq(&self, other: &Self) -> bool {
		self.text() == other.text()
	}
}

impl Program {
	fn first_given_up(&self) -> Option<PathBuf> {
		let path_set = self.given_up.get()?.read();
		path_set
			.unwrap_or_else(PoisonError::into_inner)
			.first()
			.cloned()
	}

	fn give_up(&self, path: &Path) {
		let path_set = self.given_up.get_or_init(RwLock::default);
		let _: bool = path_set
			.write()
			.unwrap_or_else(PoisonError::into_inner)
			.insert(path.to_path_buf());
	}

	fn search(&self, path: &Path) -> Option<&RegexSearch> {
		let Some(path_set) = self.given_up.get() else {
			return Some(&self.patient);
		};
		let given_up = path_set.read().unwrap_or_else(PoisonError::into_inner);
		(!given_up.contains(path)).then_some(if given_up.len() < PATIENT_PATH_LIMIT {
			&self.patient
		} else {
			&self.hasty
		})
	}
}
