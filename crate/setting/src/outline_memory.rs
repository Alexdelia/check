use std::path::Path;

use source::ModuleOutline;

use crate::{Listing, ScanMemory, SourceQuestion};

const RULE_TEXT_LIST: &[&str] = &[include_str!("outline_memory.rs"), source::RULE_TEXT];

pub(crate) fn outline_list(
	listing: &Listing<'_>,
	memory: Option<&dyn ScanMemory>,
	source_list: &[&Path],
	is_link: impl Fn(&Path) -> bool,
) -> Vec<Option<ModuleOutline>> {
	let question = SourceQuestion {
		rule_text_list: RULE_TEXT_LIST,
		source_list,
	};
	let mut outline_list: Vec<Option<ModuleOutline>> = memory
		.map_or_default(|kept| kept.recall_each(&question))
		.into_iter()
		.map(|answer| serde_json::from_slice(&answer?).ok())
		.collect();
	outline_list.resize(source_list.len(), None);
	let missing_list: Vec<(&Path, &mut Option<ModuleOutline>)> = source_list
		.iter()
		.copied()
		.zip(&mut outline_list)
		.filter(|(path, outline)| outline.is_none() && !is_link(path))
		.collect();
	if missing_list.is_empty() {
		return outline_list;
	}
	let path_list: Vec<&Path> = missing_list.iter().map(|(path, _)| *path).collect();
	let content_list = (listing.read_list)(&path_list);
	let has_fresh = content_list.iter().any(Option::is_some);
	for ((_, outline), content) in missing_list.into_iter().zip(content_list) {
		*outline = content.map(|text| ModuleOutline::of(&String::from_utf8_lossy(&text)));
	}
	if let Some(kept) = memory.filter(|_| has_fresh) {
		let answer_list: Vec<Option<Vec<u8>>> = outline_list
			.iter()
			.map(|outline| serde_json::to_vec(outline.as_ref()?).ok())
			.collect();
		kept.keep_each(&question, &answer_list);
	}
	outline_list
}
