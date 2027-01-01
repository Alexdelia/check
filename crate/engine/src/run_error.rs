use std::path::Path;

use app::Exit;
use finding::plain_text;
use shell::ShellError;
use ui::{Notice, Prose, prose, resource};
use workspace::{OpenCause, OpenError, OpenErrorKind};

use crate::message::message;
use crate::problem_exit;

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct RunError {
	pub cause: Option<Box<OpenCause>>,
	pub column: Option<u32>,
	pub exit: Exit,
	pub help: Option<String>,
	pub is_missing_setting: bool,
	pub line: Option<u32>,
	pub message: String,
	pub path: Option<String>,
}

impl RunError {
	pub(crate) fn detail_text(&self) -> Option<String> {
		let cause = self.cause.as_ref()?;
		let log = cause
			.log
			.as_ref()
			.map(|path| format!("log: {path}", path = path.display()));
		let line_list: Vec<String> = cause.detail_list.iter().cloned().chain(log).collect();
		(!line_list.is_empty()).then(|| {
			format!(
				"{text}\n",
				text = plain_text(line_list.join("\n").as_bytes())
			)
		})
	}

	pub(crate) const fn new(exit: Exit, message: String) -> Self {
		Self {
			cause: None,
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
		Self {
			cause: error.cause,
			column: error.column,
			help: error.help,
			is_missing_setting: error.kind == OpenErrorKind::Missing,
			line: error.line,
			path: error.path.map(|path| path.display().to_string()),
			..Self::new(problem_exit(error.kind), error.message)
		}
	}
}

impl From<&ShellError> for RunError {
	fn from(error: &ShellError) -> Self {
		let known = error.place.as_ref();
		Self {
			column: known.and_then(|place| place.column),
			help: error.help.as_deref().map(str::to_owned),
			line: known.map(|place| place.line),
			path: known.map(|place| place.path.display().to_string()),
			..Self::new(
				if error.is_absent {
					Exit::Unavailable
				} else {
					Exit::Code(1)
				},
				error.message.clone(),
			)
		}
	}
}
