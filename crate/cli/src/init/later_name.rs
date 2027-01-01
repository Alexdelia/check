use super::source_hook::SourceHook;

const LATER_LIST: [LaterName; 2] = [
	LaterName {
		glob_list: &["*.md", "*.yaml", "*.yml"],
		id_list: &["biome-check", "biome-format"],
		since: &[2, 6, 3],
		source: "biomejs/pre-commit",
	},
	LaterName {
		glob_list: &["*.markdown", "*.md"],
		id_list: &["ruff-format"],
		since: &[0, 16, 5],
		source: "/ruff-pre-commit",
	},
];

struct LaterName {
	glob_list: &'static [&'static str],
	id_list: &'static [&'static str],
	since: &'static [u32],
	source: &'static str,
}

pub(super) fn later_name_list(hook: &SourceHook) -> Vec<String> {
	let source = hook.repository_name();
	LATER_LIST
		.iter()
		.filter(|later| later.id_list.contains(&hook.id.as_str()) && source.ends_with(later.source))
		.filter(|later| {
			!hook
				.revision
				.as_deref()
				.is_some_and(|revision| is_before(revision, later.since))
		})
		.flat_map(|later| later.glob_list)
		.map(|&glob| glob.to_owned())
		.collect()
}

fn is_before(revision: &str, since: &[u32]) -> bool {
	version(revision).is_some_and(|found| {
		found
			.iter()
			.zip(since)
			.find(|(own, other)| own != other)
			.is_some_and(|(own, other)| own < other)
	})
}

fn version(revision: &str) -> Option<Vec<u32>> {
	let part_list: Vec<u32> = revision
		.strip_prefix('v')
		.unwrap_or(revision)
		.split('.')
		.map_while(|part| {
			let end = part
				.find(|letter: char| !letter.is_ascii_digit())
				.unwrap_or(part.len());
			part.get(..end)?.parse().ok()
		})
		.collect();
	(part_list.len() > 1).then_some(part_list)
}
