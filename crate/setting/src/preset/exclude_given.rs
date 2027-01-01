use crate::config_table::ConfigTable;

const MANY_LINE_FLAG: &str = "x";
const ONE_LINE_FLAG: &str = "-x";

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(crate) struct ExcludeGiven {
	pub flag: String,
	pub key: Vec<String>,
}

impl ExcludeGiven {
	pub(super) fn word_list(&self, table: &ConfigTable) -> Vec<String> {
		let pattern_list: Vec<String> = self
			.key
			.iter()
			.flat_map(|key| table.text_list(key))
			.filter(|pattern| !pattern.trim().is_empty())
			.map(|pattern| grouped(&pattern))
			.collect();
		if pattern_list.is_empty() {
			Vec::new()
		} else {
			vec![self.flag.clone(), pattern_list.join("|")]
		}
	}
}

fn grouped(pattern: &str) -> String {
	if pattern.contains('\n') {
		format!("(?{MANY_LINE_FLAG}:{pattern}\n)")
	} else {
		format!("(?{ONE_LINE_FLAG}:{pattern})")
	}
}
