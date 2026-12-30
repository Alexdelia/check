use std::os::unix::ffi::OsStrExt as _;
use std::path::PathBuf;

use serde::{Deserialize as _, Deserializer, Serialize as _, Serializer};

use crate::byte_text;

pub(crate) fn deserialize<'text, D>(deserializer: D) -> Result<Option<PathBuf>, D::Error>
where
	D: Deserializer<'text>,
{
	Option::<String>::deserialize(deserializer)
		.map(|stored| stored.map(|text| byte_text::path(&text)))
}

pub(crate) fn serialize<'path, P, S>(path: P, serializer: S) -> Result<S::Ok, S::Error>
where
	P: IntoIterator<Item = &'path PathBuf>,
	S: Serializer,
{
	path.into_iter()
		.next()
		.map(|known| byte_text::decode(known.as_os_str().as_bytes()))
		.serialize(serializer)
}
