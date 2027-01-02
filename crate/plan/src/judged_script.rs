use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;

use setting::{Check, UnitRule};

use crate::survey::Survey;

#[derive(Debug, Default)]
pub(crate) struct JudgedScript<'plan> {
	position_map: OnceLock<HashMap<&'plan str, HashSet<usize>>>,
}

impl<'plan> JudgedScript<'plan> {
	pub(crate) fn holds(
		&self,
		survey: &Survey<'_>,
		check_list: &'plan [Check],
		preset: &str,
		position: usize,
	) -> bool {
		self.position_map
			.get_or_init(|| position_map(survey, check_list))
			.get(preset)
			.is_some_and(|position_set| position_set.contains(&position))
	}
}

fn position_map<'plan>(
	survey: &Survey<'_>,
	check_list: &'plan [Check],
) -> HashMap<&'plan str, HashSet<usize>> {
	let mut position_map: HashMap<&str, HashSet<usize>> = HashMap::new();
	for check in check_list {
		if let Some(preset) = &check.preset
			&& check.unit == UnitRule::File
			&& !check.file.shebang_list.is_empty()
		{
			position_map
				.entry(preset)
				.or_default()
				.extend(survey.unit_file_list(&check.file));
		}
	}
	position_map
}
