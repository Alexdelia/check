use app::{Context, Exit};
use serde_json::Value;
use ui::{
	Ansi, Fragment, GlyphMode, Markup, Mode, Notice, OutputOption, Plain, Prose, Serializer, Stdio,
	report_error, report_info, report_warning,
};

use crate::failure::Failure;
use crate::failure_document::failure_document;
use crate::table::{Cell, line_list};

#[derive(Debug)]
pub(crate) struct Screen<'screen> {
	json: bool,
	mode: Mode,
	stdio: &'screen mut Stdio,
}

impl<'screen> Screen<'screen> {
	pub(crate) fn document(&mut self, document: &Value) -> Result<(), Failure> {
		self.stdio
			.machine()
			.json(document)
			.map_err(|error| Failure::unwritten(&error))
	}

	pub(crate) fn failed(&mut self, failure: &Failure) -> Exit {
		if failure.message.is_empty() {
			return failure.exit;
		}
		let written = if self.json {
			let document = failure_document(failure, self.mode.theme);
			self.stdio.machine().json(&document)
		} else {
			report_error(self.stdio, self.mode, &failure.notice())
		};
		written.map_or(Exit::IoError, |()| failure.exit)
	}

	pub(crate) fn info(&mut self, fragment_list: &[Fragment]) -> Result<(), Failure> {
		report_info(self.stdio, self.mode, fragment_list)
			.map_err(|error| Failure::unwritten(&error))
	}

	pub(crate) fn new(context: &'screen mut Context<'_>, option: OutputOption, json: bool) -> Self {
		let mode = ui::mode(
			&option,
			context.stdio.terminal(),
			&context.env.ui,
			context.theme,
		);
		Self::on(&mut *context.stdio, mode, json)
	}

	pub(crate) fn notice(&mut self, text: &str) -> Result<(), Failure> {
		self.stdio
			.machine()
			.err(&format!("{text}\n"))
			.map_err(|error| Failure::unwritten(&error))
	}

	pub(crate) const fn on(stdio: &'screen mut Stdio, mode: Mode, json: bool) -> Self {
		Self { json, mode, stdio }
	}

	pub(crate) fn reported(&mut self, result: Result<Exit, Failure>) -> Exit {
		result.unwrap_or_else(|failure| self.failed(&failure))
	}

	fn serializer(&self) -> Box<dyn Serializer> {
		let theme = self.mode.theme;
		if self.mode.markup {
			Box::new(Markup::new(theme))
		} else if self.mode.color.stdout {
			let glyph = if self.mode.live {
				self.mode.glyph
			} else {
				GlyphMode::Ascii
			};
			Box::new(Ansi::new(theme, glyph, true))
		} else {
			Box::new(Plain::new(theme))
		}
	}

	pub(crate) fn table(&mut self, row_list: &[Vec<Cell>]) -> Result<(), Failure> {
		let serializer = self.serializer();
		let text: String = line_list(row_list)
			.iter()
			.flat_map(|line| [serializer.line(line).trim_end().to_owned(), "\n".to_owned()])
			.collect();
		self.text(&text)
	}

	pub(crate) fn text(&mut self, text: &str) -> Result<(), Failure> {
		self.stdio
			.machine()
			.out(text)
			.map_err(|error| Failure::unwritten(&error))
	}

	pub(crate) fn warning(&mut self, prose: Prose, help: Option<Prose>) -> Result<(), Failure> {
		report_warning(self.stdio, self.mode, &Notice { help, prose })
			.map_err(|error| Failure::unwritten(&error))
	}
}
