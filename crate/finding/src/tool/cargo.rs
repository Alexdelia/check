use std::collections::HashSet;

use serde::Deserialize;

use crate::diagnostic_block::{Margin, block_list};
use crate::document::{Piece, piece_list};
use crate::report::Report;
use crate::tool::cargo_diagnostic::Diagnostic;
use crate::tool::network_failure::is_network_failure;
use crate::tool::{Output, cargo_block};
use crate::{Finding, Parsed, Severity};

#[derive(Debug, Deserialize)]
#[serde(rename_all = "kebab-case", tag = "reason")]
enum Message {
	CompilerMessage {
		message: Box<Diagnostic>,
	},
	#[serde(other)]
	Other,
}

#[derive(Default)]
struct Reader {
	has_error: bool,
	rendered_set: HashSet<String>,
	report: Report,
}

impl Reader {
	fn add(&mut self, finding: Finding) {
		self.has_error |= finding.severity == Severity::Error;
		self.report.add(finding);
	}

	fn read_diagnostic(&mut self, diagnostic: Diagnostic) {
		let finding = diagnostic.finding();
		match (diagnostic.into_text(), finding.clone()) {
			(Ok(rendered), _) => {
				if self.rendered_set.insert(rendered.clone()) {
					self.report.block(&rendered);
				}
			}
			(Err(_), Some(found)) => self.report.describe(found),
			(Err(message), None) => self.report.line(&message),
		}
		if let Some(found) = finding {
			self.add(found);
		}
	}

	fn read_stderr(&mut self, stderr: &str) {
		for block in block_list(stderr, Margin::None) {
			if cargo_block::is_reported_elsewhere(&block, self.has_error) {
				continue;
			}
			let found = cargo_block::finding(&block);
			if is_network_failure(&found) {
				self.report.refuse(&found.message);
			} else {
				self.add(found);
			}
		}
		self.report.text(stderr);
	}

	fn read_stdout(&mut self, stdout: &str) {
		for piece in piece_list(stdout) {
			match piece {
				Piece::Document(Message::CompilerMessage { message }) => {
					self.read_diagnostic(*message);
				}
				Piece::Document(Message::Other) => {}
				Piece::Line(line) => self.report.line(line),
				Piece::Unread => self.report.refuse_unread(),
			}
		}
	}
}

pub(crate) fn parse(output: Output<'_>) -> Parsed {
	let mut reader = Reader::default();
	reader.read_stdout(output.stdout);
	reader.read_stderr(output.stderr);
	reader.report.finish()
}
