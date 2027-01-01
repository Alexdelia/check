use std::collections::BTreeSet;
use std::env;
use std::fs;
use std::path::{Path, PathBuf};

use crate::kept_file::digest;
use crate::listing_memory::Variable;
use crate::record::path_of;
use crate::{Git, Stamp};

const ATTRIBUTE_KEY: &[u8] = b"core.attributesfile";
const CONDITION_LIST: [&[u8]; 3] = [b"gitdir:", b"gitdir/i:", b"hasconfig:remote.*.url:"];
const CONDITIONAL_PREFIX: &[u8] = b"includeif.";
const CONFIG_VARIABLE_LIST: [&str; 2] = ["GIT_CONFIG_GLOBAL", "GIT_CONFIG_SYSTEM"];
const EXCLUDE_KEY: &[u8] = b"core.excludesfile";
const FILE_ORIGIN: &[u8] = b"file:";
const INCLUDE_KEY: &[u8] = b"include.path";
const PROGRAM: &str = "git";
const SEARCH_PATH: &str = "PATH";
const SYSTEM_FILE_LIST: [&str; 2] = ["etc/gitattributes", "etc/gitconfig"];
const VARIABLE_LIST: [&str; 6] = [
	"GIT_ATTR_NOSYSTEM",
	"GIT_CONFIG_GLOBAL",
	"GIT_CONFIG_NOSYSTEM",
	"GIT_CONFIG_SYSTEM",
	"HOME",
	"XDG_CONFIG_HOME",
];

#[derive(Clone, Copy)]
pub(crate) struct IgnoreSource<'git> {
	pub git: &'git Git<'git>,
	pub root: &'git Path,
	pub variable: Variable<'git>,
}

impl IgnoreSource<'_> {
	fn config_home(&self) -> Option<PathBuf> {
		(self.variable)("XDG_CONFIG_HOME")
			.filter(|value| !value.is_empty())
			.map(PathBuf::from)
			.or_else(|| self.home().map(|home| home.join(".config")))
	}

	fn expanded(&self, value: &[u8]) -> Option<PathBuf> {
		match value {
			[b'~', b'/', rest @ ..] => self.home().map(|home| home.join(path_of(rest))),
			[b'~' | b'%' | b':', ..] => None,
			_ => Some(path_of(value)),
		}
	}

	fn home(&self) -> Option<PathBuf> {
		(self.variable)("HOME").map(PathBuf::from)
	}

	pub(crate) fn place_name(&self) -> String {
		let mut listed = Vec::new();
		let mut push = |value: Option<&[u8]>| {
			listed.push(u8::from(value.is_some()));
			listed.extend_from_slice(value.unwrap_or_default());
			listed.push(0);
		};
		for name in VARIABLE_LIST {
			let value = (self.variable)(name);
			push(value.as_ref().map(|text| text.as_encoded_bytes()));
		}
		for place in [self.git.common_dir(), self.git.git_dir(), self.root] {
			push(Some(place.as_os_str().as_encoded_bytes()));
		}
		let program = self.program();
		push(
			program
				.as_ref()
				.map(|path| path.as_os_str().as_encoded_bytes()),
		);
		let stamp = program
			.and_then(|path| fs::metadata(path).ok())
			.map(|metadata| format!("{stamp:?}", stamp = Stamp::of(&metadata)));
		push(stamp.as_deref().map(str::as_bytes));
		format!("{name:016x}", name = digest(&listed))
	}

	pub(crate) fn place_set(&self) -> Option<BTreeSet<PathBuf>> {
		let call = self
			.git
			.steady_call(&["config", "--list", "--show-origin", "-z"]);
		let captured = self.git.passed(&call).ok()?;
		let mut place_set = self.usual_place_set();
		let config_home = self.config_home();
		let mut attribute = config_home.as_ref().map(|home| home.join("git/attributes"));
		let mut exclude = config_home.map(|home| home.join("git/ignore"));
		let mut field_iter = captured.stdout.split(|byte| *byte == 0);
		while let (Some(origin), Some(pair)) = (field_iter.next(), field_iter.next()) {
			let file = origin
				.strip_prefix(FILE_ORIGIN)
				.map(|path| self.root.join(path_of(path)));
			let mut part_iter = pair.splitn(2, |byte| *byte == b'\n');
			let key = part_iter.next().unwrap_or_default().to_ascii_lowercase();
			let value = part_iter.next().unwrap_or_default();
			if key == ATTRIBUTE_KEY {
				attribute = Some(self.root.join(self.expanded(value)?));
			}
			if key == EXCLUDE_KEY {
				exclude = Some(self.root.join(self.expanded(value)?));
			}
			if is_include(&key)? {
				let folder = file.as_deref().and_then(Path::parent).unwrap_or(self.root);
				let _: bool = place_set.insert(folder.join(self.expanded(value)?));
			}
			place_set.extend(file);
		}
		place_set.extend(attribute);
		place_set.extend(exclude);
		Some(place_set)
	}

	fn program(&self) -> Option<PathBuf> {
		env::split_paths(&(self.variable)(SEARCH_PATH)?)
			.map(|folder| folder.join(PROGRAM))
			.find_map(|place| fs::canonicalize(place).ok())
	}

	fn usual_place_set(&self) -> BTreeSet<PathBuf> {
		let common = self.git.common_dir();
		let program = self.program().unwrap_or_default();
		let prefix_iter = program.ancestors().skip(2).chain([Path::new("/")]);
		let system_iter =
			prefix_iter.flat_map(|prefix| SYSTEM_FILE_LIST.map(|name| prefix.join(name)));
		[
			Some(common.join("config")),
			Some(common.join("info/attributes")),
			Some(common.join("info/exclude")),
			Some(self.git.git_dir().join("config.worktree")),
			self.config_home().map(|home| home.join("git/config")),
			self.home().map(|home| home.join(".gitconfig")),
		]
		.into_iter()
		.flatten()
		.chain(system_iter)
		.chain(
			CONFIG_VARIABLE_LIST
				.into_iter()
				.filter_map(|name| (self.variable)(name).map(|value| self.root.join(value))),
		)
		.collect()
	}
}

pub(crate) fn content_digest(place: &Path) -> u64 {
	let kind: &[u8] = if place.is_symlink() {
		b"link"
	} else {
		b"content"
	};
	match fs::read(place) {
		Ok(content) => digest(&[kind, &content].concat()),
		Err(error) => digest(format!("{kind:?}", kind = error.kind()).as_bytes()),
	}
}

fn is_include(key: &[u8]) -> Option<bool> {
	let Some(condition) = key.strip_prefix(CONDITIONAL_PREFIX) else {
		return Some(key == INCLUDE_KEY);
	};
	CONDITION_LIST
		.iter()
		.any(|known| condition.starts_with(known))
		.then_some(true)
}
