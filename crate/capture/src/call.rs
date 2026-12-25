use std::ffi::{OsStr, OsString};
use std::iter;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Call {
	argument_list: Vec<OsString>,
	directory: PathBuf,
	env_list: Vec<CallEnv>,
	inherits_env: bool,
	program: OsString,
	stdin: Vec<u8>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CallEnv {
	pub name: OsString,
	pub value: Option<OsString>,
}

impl Call {
	#[must_use]
	pub fn argument<A>(mut self, argument: A) -> Self
	where
		A: Into<OsString>,
	{
		self.argument_list.push(argument.into());
		self
	}

	#[must_use]
	pub fn argument_list<L>(mut self, argument_list: L) -> Self
	where
		L: IntoIterator<Item: Into<OsString>>,
	{
		self.argument_list
			.extend(argument_list.into_iter().map(Into::into));
		self
	}

	#[must_use]
	pub fn argv(&self) -> Vec<&OsStr> {
		iter::once(self.program.as_os_str())
			.chain(self.argument_list.iter().map(OsString::as_os_str))
			.collect()
	}

	#[must_use]
	pub fn directory(&self) -> &Path {
		&self.directory
	}

	#[must_use]
	pub fn env<N, V>(mut self, name: N, value: V) -> Self
	where
		N: Into<OsString>,
		V: Into<OsString>,
	{
		self.env_list.push(CallEnv {
			name: name.into(),
			value: Some(value.into()),
		});
		self
	}

	#[must_use]
	pub const fn env_clear(mut self) -> Self {
		self.inherits_env = false;
		self
	}

	#[must_use]
	pub fn env_list(&self) -> &[CallEnv] {
		&self.env_list
	}

	#[must_use]
	pub fn env_remove<N>(mut self, name: N) -> Self
	where
		N: Into<OsString>,
	{
		self.env_list.push(CallEnv {
			name: name.into(),
			value: None,
		});
		self
	}

	#[must_use]
	pub const fn inherits_env(&self) -> bool {
		self.inherits_env
	}

	#[must_use]
	pub fn new<P, D>(program: P, directory: D) -> Self
	where
		P: Into<OsString>,
		D: Into<PathBuf>,
	{
		Self {
			argument_list: Vec::new(),
			directory: directory.into(),
			env_list: Vec::new(),
			inherits_env: true,
			program: program.into(),
			stdin: Vec::new(),
		}
	}

	#[must_use]
	pub fn stdin(&self) -> &[u8] {
		&self.stdin
	}

	#[must_use]
	pub fn with_stdin<B>(mut self, byte_list: B) -> Self
	where
		B: Into<Vec<u8>>,
	{
		self.stdin = byte_list.into();
		self
	}
}
