use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use finding::{Finding, Guess};

pub(crate) struct GuessShare {
	own_map: HashMap<PathBuf, Vec<Finding>>,
	rest: Option<Guess>,
}

impl GuessShare {
	pub(crate) fn of(file_list: &[PathBuf], guess: &Guess) -> Self {
		let file_set: HashSet<&Path> = file_list.iter().map(PathBuf::as_path).collect();
		let mut own_map: HashMap<PathBuf, Vec<Finding>> = HashMap::new();
		let mut rest = Vec::new();
		for finding in &guess.finding_list {
			match finding
				.path
				.as_ref()
				.filter(|path| file_set.contains(path.as_path()))
			{
				Some(path) => own_map
					.entry(path.clone())
					.or_default()
					.push(finding.clone()),
				None => rest.push(finding.clone()),
			}
		}
		Self {
			own_map,
			rest: Some(Guess {
				finding_list: rest,
				..guess.clone()
			}),
		}
	}

	pub(crate) fn taken(&mut self, file: &Path) -> Guess {
		let own_list = self.own_map.remove(file).unwrap_or_default();
		let rest = self.rest.take().unwrap_or_else(|| Guess {
			is_whole: true,
			..Guess::default()
		});
		Guess {
			finding_list: [own_list, rest.finding_list].concat(),
			..rest
		}
	}
}
