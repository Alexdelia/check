use std::ffi::OsString;
use std::os::unix::ffi::OsStringExt as _;
use std::path::{Path, PathBuf};

const FIELD_COUNT: usize = 3;
const FILE_ORIGIN: &[u8] = b"file:";

#[derive(Debug)]
pub(crate) struct HooksPathSetting {
	is_alone: bool,
	origin: Vec<u8>,
	scope: SettingScope,
	value: PathBuf,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum SettingScope {
	Command,
	Local,
	Outside,
	Worktree,
}

impl HooksPathSetting {
	pub(crate) const fn is_alone(&self) -> bool {
		self.is_alone
	}

	pub(crate) fn origin(&self) -> &[u8] {
		&self.origin
	}

	pub(crate) fn origin_path(&self) -> PathBuf {
		let path = self
			.origin
			.strip_prefix(FILE_ORIGIN)
			.unwrap_or(&self.origin);
		PathBuf::from(OsString::from_vec(path.to_vec()))
	}

	pub(crate) fn parse(scope_origin_value_list: &[u8]) -> Option<Self> {
		let field_list: Vec<&[u8]> = scope_origin_value_list.split(|byte| *byte == 0).collect();
		let (entry_list, _) = field_list.as_chunks::<FIELD_COUNT>();
		let [scope, origin, value] = *entry_list.last()?;
		Some(Self {
			is_alone: entry_list
				.iter()
				.all(|entry| entry.starts_with(&[scope, origin])),
			origin: origin.to_vec(),
			scope: SettingScope::from_name(scope),
			value: PathBuf::from(OsString::from_vec(value.to_vec())),
		})
	}

	pub(crate) const fn scope(&self) -> SettingScope {
		self.scope
	}

	pub(crate) fn value(&self) -> &Path {
		&self.value
	}
}

impl SettingScope {
	const fn from_name(name: &[u8]) -> Self {
		match name {
			b"command" => Self::Command,
			b"local" => Self::Local,
			b"worktree" => Self::Worktree,
			_ => Self::Outside,
		}
	}
}
