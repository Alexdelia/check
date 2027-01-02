use crate::git_env::{Config, STEADY_CONFIG_LIST};
use crate::record::split_once;
use crate::snapshot_store::CONFIG_LIST;
use crate::{Git, GitError, ObjectFormat};

const ARGUMENT_LIST: [&str; 5] = ["config", "--list", "--null", "--show-scope", "--includes"];
const CORE: &[u8] = b"core";
const LEFT_OUT_SECTION_LIST: [&[u8]; 4] = [b"extensions", b"hook", b"include", b"includeif"];
const SCOPE_LIST: [&[u8]; 2] = [b"local", b"worktree"];
const SHA1_START: &str = "[core]\n\trepositoryformatversion = 0\n\tbare = false\n";
const SHA256_START: &str = "[core]\n\trepositoryformatversion = 1\n\tbare = false\n[extensions]\n\tobjectformat = sha256\n";
const TOLD_CORE_NAME_LIST: [&[u8]; 6] = [
	b"abbrev",
	b"commentchar",
	b"commentstring",
	b"notesref",
	b"quotepath",
	b"whitespace",
];

struct ConfigEntry<'output> {
	name: &'output [u8],
	section: &'output [u8],
	subsection: Option<&'output [u8]>,
	value: Option<&'output [u8]>,
}

impl<'output> ConfigEntry<'output> {
	fn counts(&self) -> bool {
		if self.section == CORE {
			return self.subsection.is_none() && TOLD_CORE_NAME_LIST.contains(&self.name);
		}
		!LEFT_OUT_SECTION_LIST.contains(&self.section)
	}

	fn of(record: &'output [u8]) -> Option<Self> {
		let (key, value) = split_once(record, b'\n')
			.map_or((record, None), |(key, value)| (key, Some(value)));
		let (section, rest) = split_once(key, b'.')?;
		let last = rest.iter().rposition(|byte| *byte == b'.');
		let (subsection, name) = match last {
			Some(position) => {
				let (subsection, name) = rest.split_at_checked(position)?;
				(Some(subsection), name.strip_prefix(b".")?)
			}
			None => (None, rest),
		};
		Some(Self {
			name,
			section,
			subsection,
			value,
		})
	}

	fn text(&self) -> Vec<u8> {
		let subsection = self.subsection.map_or_default(|name| {
			[b" \"".as_slice(), &escaped(name), b"\""].concat()
		});
		let value = self.value.map_or_default(|text| {
			[b" = \"".as_slice(), &escaped(text), b"\""].concat()
		});
		[
			b"[",
			self.section,
			&subsection,
			b"]\n\t",
			self.name,
			&value,
			b"\n",
		]
		.concat()
	}
}

pub(crate) fn copied_config(git: &Git<'_>) -> Result<Vec<u8>, GitError> {
	let call = git.plain_call(&ARGUMENT_LIST);
	let captured = git.passed(&call)?;
	let mut text = steady_text(git.format()).into_bytes();
	let mut field_list = captured.stdout.split(|byte| *byte == 0);
	while let Some(scope) = field_list.next().filter(|scope| !scope.is_empty()) {
		let entry = field_list
			.next()
			.and_then(ConfigEntry::of)
			.ok_or_else(|| GitError::output(&call))?;
		if SCOPE_LIST.contains(&scope) && entry.counts() {
			text.extend(entry.text());
		}
	}
	Ok(text)
}

fn escaped(text: &[u8]) -> Vec<u8> {
	text.iter()
		.flat_map(|byte| match *byte {
			b'\n' => vec![b'\\', b'n'],
			b'"' | b'\\' => vec![b'\\', *byte],
			ordinary => vec![ordinary],
		})
		.collect()
}

fn steady_text(format: ObjectFormat) -> String {
	let start = match format {
		ObjectFormat::Sha1 => SHA1_START,
		ObjectFormat::Sha256 => SHA256_START,
	};
	STEADY_CONFIG_LIST
		.iter()
		.chain(&CONFIG_LIST)
		.filter_map(|(key, value): &Config| Some((key.split_once('.')?, value)))
		.fold(start.to_owned(), |text, ((section, name), value)| {
			format!("{text}[{section}]\n\t{name} = {value}\n")
		})
}
