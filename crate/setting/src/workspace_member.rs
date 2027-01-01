use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use globset::{GlobBuilder, GlobMatcher};
use source::SourceTree as _;
use toml::Table;

use crate::listed_source::ListedSource;
use crate::manifest::{before_glob, is_left_out, string_list};
use crate::relative_path::resolved;

const EVERYTHING: &str = "**";
const SEPARATOR: char = '/';

type ManifestMap = BTreeMap<PathBuf, Table>;

pub(crate) fn member_list(
	workspace: &Table,
	root: &Path,
	tree: &ListedSource<'_, '_>,
	manifest_map: &ManifestMap,
) -> Vec<PathBuf> {
	string_list(workspace, "members")
		.into_iter()
		.flat_map(|member| {
			let literal = before_glob(member);
			if literal == member {
				return resolved(root, Path::new(member)).into_iter().collect();
			}
			let end = literal
				.rfind(SEPARATOR)
				.map_or(0, |at| at.saturating_add(1));
			let (before, pattern) = member.split_at_checked(end).unwrap_or(("", member));
			resolved(root, Path::new(before)).map_or_default(|base| {
				matching_list(&tree.real_path(&base), pattern, tree, manifest_map)
			})
		})
		.filter(|folder| !is_left_out(workspace, root, folder))
		.map(|folder| tree.real_path(&folder))
		.collect()
}

fn matcher(pattern: &str) -> Option<GlobMatcher> {
	let mut text = String::with_capacity(pattern.len());
	for letter in pattern.trim_end_matches(SEPARATOR).chars() {
		match letter {
			'{' | '}' => text.extend(['[', letter, ']']),
			_ => text.push(letter),
		}
	}
	GlobBuilder::new(&text)
		.literal_separator(true)
		.backslash_escape(false)
		.build()
		.ok()
		.map(|glob| glob.compile_matcher())
}

fn matching_list(
	base: &Path,
	pattern: &str,
	tree: &ListedSource<'_, '_>,
	manifest_map: &ManifestMap,
) -> Vec<PathBuf> {
	let known = matcher(pattern);
	let matches = |path: &Path| {
		path.strip_prefix(base).is_ok_and(|inside| {
			known.as_ref().is_none_or(|glob| glob.is_match(inside))
				|| (inside.as_os_str().is_empty() && pattern == EVERYTHING)
		})
	};
	let link_list = tree
		.below(base)
		.filter(|path| matches(path) && tree.is_link(path));
	manifest_map
		.keys()
		.map(PathBuf::as_path)
		.filter(|folder| matches(folder))
		.chain(link_list)
		.map(Path::to_path_buf)
		.collect()
}
