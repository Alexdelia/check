use std::ffi::OsString;
use std::os::unix::ffi::OsStringExt as _;
use std::path::{Component, Path, PathBuf};

const FILE_SCHEME: &str = "file";
const PACKAGE_SCHEME: &str = "package";
const SDK_SCHEME: &str = "dart";

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum Uri {
	Package { name: String, path: PathBuf },
	Path(PathBuf),
	Sdk,
	Unknown,
}

impl Uri {
	fn package(rest: &str) -> Self {
		let whole = joined(Path::new(""), &decoded(rest));
		let mut part_iterator = whole.components();
		match part_iterator.next() {
			Some(Component::Normal(first)) => {
				first.to_str().map_or(Self::Unknown, |name| Self::Package {
					name: name.to_owned(),
					path: part_iterator.as_path().to_path_buf(),
				})
			}
			_ => Self::Unknown,
		}
	}

	pub(crate) fn parse(text: &str) -> Self {
		let address = text
			.split(['?', '#'])
			.next()
			.unwrap_or_default()
			.replace('\\', "/");
		let Some((scheme, rest)) = scheme_of(&address) else {
			return if address.starts_with("//") {
				Self::Unknown
			} else {
				Self::Path(decoded(&address))
			};
		};
		match scheme.to_ascii_lowercase().as_str() {
			FILE_SCHEME => {
				let place = rest
					.strip_prefix("//")
					.map(|host| host.strip_prefix("localhost").unwrap_or(host));
				place
					.or(Some(rest))
					.filter(|path| path.starts_with('/'))
					.map_or(Self::Unknown, |path| Self::Path(decoded(path)))
			}
			PACKAGE_SCHEME => Self::package(rest),
			SDK_SCHEME => Self::Sdk,
			_ => Self::Unknown,
		}
	}
}

pub(crate) fn joined(folder: &Path, path: &Path) -> PathBuf {
	let mut whole = PathBuf::new();
	for component in folder.join(path).components() {
		match component {
			Component::CurDir => {}
			Component::ParentDir
				if (whole.file_name().is_some() && whole.pop()) || whole.has_root() => {}
			Component::Normal(_)
			| Component::ParentDir
			| Component::Prefix(_)
			| Component::RootDir => whole.push(component),
		}
	}
	whole
}

fn decoded(text: &str) -> PathBuf {
	let mut byte_list = Vec::with_capacity(text.len());
	let mut rest = text.as_bytes();
	while let Some((&first, after)) = rest.split_first() {
		let coded = (first == b'%')
			.then(|| after.split_at_checked(2))
			.flatten()
			.and_then(|(digit_list, end)| {
				let digit_text = str::from_utf8(digit_list).ok()?;
				Some((u8::from_str_radix(digit_text, 16).ok()?, end))
			});
		let (byte, end) = coded.unwrap_or((first, after));
		byte_list.push(byte);
		rest = end;
	}
	PathBuf::from(OsString::from_vec(byte_list))
}

fn scheme_of(address: &str) -> Option<(&str, &str)> {
	address.split_once(':').filter(|(scheme, _)| {
		scheme.starts_with(|letter: char| letter.is_ascii_alphabetic())
			&& scheme
				.chars()
				.all(|letter| letter.is_ascii_alphanumeric() || matches!(letter, '+' | '-' | '.'))
	})
}
