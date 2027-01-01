use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};

use app::Exit;
use engine::problem_exit;
use hook::HookError;
use setting::SettingError;
use tree::GitError;
use ui::resource::{diagnostic, hinted_command};
use ui::{Fragment, Notice, Prose, prose};
use workspace::OpenError;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Failure {
	pub exit: Exit,
	pub help: Option<Prose>,
	pub message: String,
	pub place: Option<Place>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Place {
	pub column: Option<u32>,
	pub line: Option<u32>,
	pub path: PathBuf,
}

impl Failure {
	pub(crate) fn at(path: &Path, error: &io::Error) -> Self {
		Self {
			place: Some(Place {
				path: path.to_path_buf(),
				..Place::default()
			}),
			..Self::new(Exit::IoError, error.to_string())
		}
	}

	pub(crate) fn new(exit: Exit, message: impl Into<String>) -> Self {
		Self {
			exit,
			help: None,
			message: message.into(),
			place: None,
		}
	}

	pub(crate) fn notice(&self) -> Notice {
		let place = self.place.as_ref().map(Place::text);
		Notice {
			help: self.help.clone(),
			prose: prose!("{}", diagnostic(place.as_deref(), None, &self.message)),
		}
	}

	pub(crate) fn unwritten(error: &io::Error) -> Self {
		let message = if error.kind() == ErrorKind::BrokenPipe {
			String::new()
		} else {
			format!("cannot write: {error}")
		};
		Self::new(Exit::IoError, message)
	}

	pub(crate) fn usage(message: impl Into<String>) -> Self {
		Self::new(Exit::Usage, message)
	}

	pub(crate) fn with_command(self, argv: &[&str]) -> Self {
		self.with_help(prose!("{}", hinted_command(argv)))
	}

	pub(crate) fn with_help(self, help: Prose) -> Self {
		Self {
			help: Some(help),
			..self
		}
	}

	pub(crate) fn with_plain_help(self, help: Option<&str>) -> Self {
		Self {
			help: help.map(plain_help),
			..self
		}
	}
}

impl Place {
	pub(crate) fn text(&self) -> String {
		[self.line, self.column]
			.into_iter()
			.map_while(|number| number)
			.fold(self.path.display().to_string(), |text, number| {
				format!("{text}:{number}")
			})
	}
}

impl From<GitError> for Failure {
	fn from(error: GitError) -> Self {
		Self::from(OpenError::from(error))
	}
}

impl From<HookError> for Failure {
	fn from(error: HookError) -> Self {
		let exit = if error.is_of_setting {
			Exit::Config
		} else {
			Exit::Usage
		};
		Self::new(exit, error.message).with_plain_help(error.help.as_deref())
	}
}

impl From<OpenError> for Failure {
	fn from(error: OpenError) -> Self {
		let help = error.help.or_else(|| {
			let log = error.cause?.log?;
			Some(format!("the whole output: {log}", log = log.display()))
		});
		Self {
			place: error.path.map(|path| Place {
				column: error.column,
				line: error.line,
				path,
			}),
			..Self::new(problem_exit(error.kind), error.message).with_plain_help(help.as_deref())
		}
	}
}

impl From<SettingError> for Failure {
	fn from(error: SettingError) -> Self {
		Self::from(OpenError::from(error))
	}
}

fn plain_help(help: &str) -> Prose {
	prose!("{}", plain(help))
}

fn plain(text: &str) -> Fragment {
	diagnostic(None, None, text)
}
