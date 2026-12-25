use std::path::Path;

use app::Exit;
use shell::ShellError;
use ui::{Notice, Prose, prose, resource};
use workspace::{OpenError, OpenErrorKind};

use crate::message::message;

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct RunError {
	pub column: Option<u32>,
	pub exit: Exit,
	pub help: Option<String>,
	pub is_missing_setting: bool,
	pub line: Option<u32>,
	pub message: String,
	pub path: Option<String>,
}

impl RunError {
	pub(crate) const fn new(exit: Exit, message: String) -> Self {
		Self {
			column: None,
			exit,
			help: None,
			is_missing_setting: false,
			line: None,
			message,
			path: None,
		}
	}

	pub(crate) fn notice(&self) -> Notice {
		Notice {
			help: self.help.as_deref().map(|help| prose!("{}", message(help))),
			prose: self.prose(),
		}
	}

	fn place(&self) -> Option<String> {
		let path = self.path.as_ref()?;
		let line = self.line.map(|line| format!(":{line}"));
		let column = line
			.as_ref()
			.and(self.column)
			.map(|column| format!(":{column}"));
		Some(format!(
			"{path}{line}{column}",
			column = column.unwrap_or_default(),
			line = line.unwrap_or_default(),
		))
	}

	fn prose(&self) -> Prose {
		self.place().map_or_else(
			|| prose!("{}", message(&self.message)),
			|place| {
				prose!(
					"{}: {}",
					resource::path::file(Path::new(&place)),
					message(&self.message)
				)
			},
		)
	}

	pub(crate) fn text(&self) -> String {
		self.place().map_or_else(
			|| self.message.clone(),
			|place| format!("{place}: {message}", message = self.message),
		)
	}

	pub(crate) fn usage(message: &str, help: &str) -> Self {
		Self {
			help: Some(help.to_owned()),
			..Self::new(Exit::Usage, message.to_owned())
		}
	}
}

impl From<OpenError> for RunError {
	fn from(error: OpenError) -> Self {
		let exit = match error.kind {
			OpenErrorKind::Missing | OpenErrorKind::Setting => Exit::Config,
			OpenErrorKind::System => Exit::Unavailable,
			OpenErrorKind::Usage => Exit::Usage,
		};
		Self {
			column: error.column,
			help: error.help,
			is_missing_setting: error.kind == OpenErrorKind::Missing,
			line: error.line,
			path: error.path.map(|path| path.display().to_string()),
			..Self::new(exit, error.message)
		}
	}
}

impl From<&ShellError> for RunError {
	fn from(error: &ShellError) -> Self {
		let known = error.place.as_ref();
		Self {
			column: known.and_then(|place| place.column),
			help: error
				.is_without_nix()
				.then(|| "enter the dev shell once, or install check with home manager".to_owned()),
			line: known.map(|place| place.line),
			path: known.map(|place| place.path.display().to_string()),
			..Self::new(Exit::Code(1), error.message.clone())
		}
	}
}
