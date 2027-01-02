use std::collections::BTreeSet;

use crate::remembered_choice::option_list;

const SIGN: char = '@';

pub(crate) fn with_argument_file(text: &str, read: &dyn Fn(&str) -> Option<String>) -> Vec<String> {
	let mut known_set = BTreeSet::new();
	let mut text_list = vec![text.to_owned()];
	let mut next_list = name_list(text);
	while let Some(name) = next_list.pop() {
		if !known_set.insert(name.clone()) {
			continue;
		}
		if let Some(found) = read(&name) {
			next_list.extend(name_list(&found));
			text_list.push(found);
		}
	}
	text_list
}

fn name_list(text: &str) -> Vec<String> {
	option_list(text)
		.filter_map(|word| word.strip_prefix(SIGN))
		.filter(|name| !name.is_empty())
		.map(str::to_owned)
		.collect()
}
