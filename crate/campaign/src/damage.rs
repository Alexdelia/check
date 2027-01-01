use crate::surroundings::Surroundings;
use crate::tree_state::FileState;

const SHOWN_COUNT: usize = 8;

pub(crate) fn damage_list(before: &Surroundings, after: &Surroundings) -> Vec<String> {
	[
		file_damage(before, after),
		folder_damage(before, after),
		git_damage(before, after),
		home_damage(before, after),
	]
	.concat()
}

fn difference(before: &FileState, after: Option<&FileState>, is_edited: bool) -> String {
	let Some(state) = after else {
		return "gone".to_owned();
	};
	[
		(before.content != state.content, "content"),
		(before.kind != state.kind, "kind"),
		(before.mode != state.mode, "mode"),
		(!is_edited && before.time != state.time, "time"),
		(!is_edited && before.inode != state.inode, "inode"),
	]
	.into_iter()
	.filter_map(|(is_other, name)| is_other.then_some(name))
	.collect::<Vec<_>>()
	.join(", ")
}

fn file_damage(before: &Surroundings, after: &Surroundings) -> Vec<String> {
	let changed = before.tree.file_map.iter().filter_map(|(path, known)| {
		let is_edited = before.edited_set.contains(path);
		let what = difference(known, after.tree.file_map.get(path), is_edited);
		(!what.is_empty()).then(|| format!("{path}: {what}", path = path.display()))
	});
	let new = after
		.tree
		.file_map
		.keys()
		.filter(|path| !before.tree.file_map.contains_key(*path))
		.map(|path| format!("{path}: new file", path = path.display()));
	changed.chain(new).collect()
}

fn folder_damage(before: &Surroundings, after: &Surroundings) -> Vec<String> {
	before
		.folder_mode
		.changed(&after.folder_mode)
		.map(|(path, _)| format!("folder ./{path}: mode", path = path.display()))
		.collect()
}

fn git_damage(before: &Surroundings, after: &Surroundings) -> Vec<String> {
	let is_expected = |name: &str| name == "status" && !before.edited_set.is_empty();
	let mut found: Vec<String> = before
		.fact_map
		.iter()
		.filter(|(name, known)| after.fact_map.get(*name) != Some(known) && !is_expected(name))
		.map(|(name, _)| format!("git: {name} changed"))
		.collect();
	if before.hook_map != after.hook_map {
		found.push("git: hooks changed".to_owned());
	}
	if !before.has_same_reference(after) {
		found.push("git: references changed".to_owned());
	}
	found.extend(
		before
			.new_lock_list(after)
			.map(|path| format!("git: {path} left behind", path = path.display())),
	);
	found
}

fn home_damage(before: &Surroundings, after: &Surroundings) -> Vec<String> {
	before
		.home_set
		.symmetric_difference(&after.home_set)
		.map(|path| {
			let word = if before.home_set.contains(path) {
				"gone"
			} else {
				"new"
			};
			format!("home: {path} is {word}", path = path.display())
		})
		.collect()
}

pub(crate) fn shown(damage_list: &[String]) -> String {
	let rest = damage_list.len().saturating_sub(SHOWN_COUNT);
	let named = damage_list
		.iter()
		.take(SHOWN_COUNT)
		.map(String::as_str)
		.collect::<Vec<_>>()
		.join("; ");
	if rest == 0 {
		named
	} else {
		format!("{named}; {rest} more")
	}
}
