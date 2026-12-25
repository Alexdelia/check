use std::collections::{BTreeSet, HashMap, HashSet};
use std::ffi::OsStr;
use std::os::unix::ffi::OsStrExt as _;
use std::path::{Path, PathBuf};

use regex::bytes::Regex;

use crate::Listing;
use crate::manifest::MANIFEST;
use crate::name_pattern::{matches_built_name, quoted_end};
use crate::relative_path::resolved;
use crate::source_sign::SourceSign;

const LENGTH_LIMIT: usize = 256;
const QUOTE_LIST: &[u8] = b"\"'\n";
const PLACEHOLDER: u8 = b'{';
const RUST: &str = "rs";
const SEPARATOR: u8 = b'/';
const VARIABLE_SIGN: u8 = b'$';

#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(crate) struct NamedPath {
	pub by_name: bool,
	pub source: PathBuf,
	pub target: PathBuf,
}

#[derive(Debug, Default)]
pub(crate) struct SourceScan {
	pub named_list: Vec<NamedPath>,
	pub sign_list: Vec<(PathBuf, SourceSign)>,
}

#[derive(Debug)]
struct Catalog<'listing> {
	directory_set: HashSet<&'listing Path>,
	is_exact: bool,
	name_map: HashMap<&'listing [u8], Vec<&'listing Path>>,
	pattern: Regex,
}

impl<'listing> Catalog<'listing> {
	fn built_list(&self, source: &Path, built: &[u8]) -> Vec<NamedPath> {
		if self.is_exact {
			return Vec::new();
		}
		self.name_map
			.values()
			.flatten()
			.filter(|path| !self.directory_set.contains(*path))
			.filter(|path| {
				path.file_name()
					.is_some_and(|name| matches_built_name(built, name))
			})
			.map(|path| NamedPath {
				by_name: true,
				source: source.to_path_buf(),
				target: path.to_path_buf(),
			})
			.collect()
	}

	fn new(candidate_list: &[&'listing Path], is_exact: bool) -> Option<Self> {
		let directory_set: HashSet<&Path> = candidate_list
			.iter()
			.flat_map(|path| path.ancestors().skip(1))
			.filter(|directory| !directory.as_os_str().is_empty())
			.collect();
		let mut name_map: HashMap<&[u8], Vec<&Path>> = HashMap::new();
		for path in candidate_list.iter().chain(&directory_set) {
			if let Some(name) = path.file_name() {
				name_map.entry(name.as_bytes()).or_default().push(path);
			}
		}
		Some(Self {
			pattern: quoted_end(
				name_map.keys().copied(),
				candidate_list,
				directory_set.iter().copied(),
			)?,
			directory_set,
			is_exact,
			name_map,
		})
	}

	fn quoted_list<'text>(&self, content: &'text [u8]) -> impl Iterator<Item = &'text [u8]> {
		self.pattern.find_iter(content).filter_map(|found| {
			let before = content.get(..found.end().saturating_sub(1))?;
			before
				.rsplit(|byte| QUOTE_LIST.contains(byte))
				.next()
				.filter(|text| text.len() <= LENGTH_LIMIT)
		})
	}

	fn target_list(&self, source: &Path, text: &[u8]) -> Vec<NamedPath> {
		let name = last_name(text);
		if name.contains(&PLACEHOLDER) {
			return self.built_list(source, name);
		}
		let Some(same_name_list) = self.name_map.get(name) else {
			return Vec::new();
		};
		let named = |by_name: bool, target: &Path| NamedPath {
			by_name,
			source: source.to_path_buf(),
			target: target.to_path_buf(),
		};
		let by_name = same_name_list
			.iter()
			.filter(|path| !self.is_exact && !self.directory_set.contains(*path))
			.map(|path| named(true, path));
		let quoted = text.contains(&SEPARATOR).then(|| without_start(text));
		let exact = quoted
			.into_iter()
			.flat_map(|path| {
				source
					.ancestors()
					.skip(1)
					.filter_map(move |directory| resolved(directory, path))
			})
			.filter(|path| same_name_list.contains(&path.as_path()))
			.map(|path| named(false, &path));
		by_name.chain(exact).collect()
	}
}

pub(crate) fn exact_scan(listing: &Listing<'_>, candidate_list: &[&Path]) -> SourceScan {
	searched(listing, Catalog::new(candidate_list, true))
}

pub(crate) fn source_scan(listing: &Listing<'_>, candidate_list: &[&Path]) -> SourceScan {
	searched(listing, Catalog::new(candidate_list, false))
}

fn searched(listing: &Listing<'_>, known: Option<Catalog<'_>>) -> SourceScan {
	let Some(catalog) = known else {
		return SourceScan::default();
	};
	let source_list: Vec<&Path> = listing
		.path_list
		.iter()
		.copied()
		.filter(|path| is_source(path))
		.collect();
	let mut named_set = BTreeSet::new();
	let mut sign_list = Vec::new();
	for (read, source) in (listing.read_list)(&source_list)
		.into_iter()
		.zip(&source_list)
	{
		let Some(content) = read else {
			continue;
		};
		let sign = SourceSign::of(source, &content);
		if sign != SourceSign::default() {
			sign_list.push((source.to_path_buf(), sign));
		}
		named_set.extend(
			catalog
				.quoted_list(&content)
				.flat_map(|text| catalog.target_list(source, text)),
		);
	}
	SourceScan {
		named_list: named_set.into_iter().collect(),
		sign_list,
	}
}

pub(crate) fn is_source(path: &Path) -> bool {
	path.extension().is_some_and(|kind| kind == RUST)
		|| path.file_name().is_some_and(|name| name == MANIFEST)
}

fn last_name(text: &[u8]) -> &[u8] {
	text.strip_suffix(&[SEPARATOR])
		.unwrap_or(text)
		.rsplit(|&byte| byte == SEPARATOR)
		.next()
		.unwrap_or_default()
}

fn without_start(text: &[u8]) -> &Path {
	let after_variable = if text.starts_with(&[VARIABLE_SIGN]) {
		text.iter()
			.position(|&byte| byte == SEPARATOR)
			.and_then(|end| text.get(end..))
			.unwrap_or_default()
	} else {
		text
	};
	let path = Path::new(OsStr::from_bytes(after_variable));
	path.strip_prefix("/").unwrap_or(path)
}
