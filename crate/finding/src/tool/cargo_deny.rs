use std::iter;
use std::path::PathBuf;
use std::sync::LazyLock;

use serde::Deserialize;
use serde::de::IgnoredAny;

use crate::byte_text;
use crate::diagnostic_block::{Margin, block_list};
use crate::document::{Piece, piece_list, position};
use crate::matcher::{Matcher, group};
use crate::report::Report;
use crate::tool::{Output, cargo_block};
use crate::{Finding, Parsed, Severity};

const HEADER: &str = "error: ";
const REQUIREMENT: &str = "version requirements that preclude updating:";
const SOLUTION: &str = "Solution:";
const SUBJECT_LIMIT: usize = 80;

static CONFIG: LazyLock<Matcher> = LazyLock::new(|| {
	Matcher::new(r"^(?P<start>failed to \w+ config) from '(?P<path>[^']+)'(?P<end>.*)$")
});

#[derive(Clone, Debug, Deserialize)]
struct Advisory {
	id: String,
}

#[derive(Clone, Debug, Deserialize)]
struct Diagnostic {
	advisory: Option<Advisory>,
	code: Option<String>,
	graphs: Option<Vec<Graph>>,
	#[serde(default)]
	labels: Vec<Label>,
	message: String,
	#[serde(default)]
	notes: Vec<String>,
	severity: String,
}

#[derive(Clone, Debug, Deserialize)]
struct Graph {
	#[serde(rename = "Krate")]
	krate: Krate,
	#[serde(default)]
	parents: Vec<Self>,
}

#[derive(Clone, Debug, Deserialize)]
struct Krate {
	name: String,
	version: String,
}

#[derive(Clone, Debug, Deserialize)]
struct Label {
	#[serde(default, deserialize_with = "position")]
	column: Option<u32>,
	#[serde(default, deserialize_with = "position")]
	line: Option<u32>,
	#[serde(default)]
	message: String,
	#[serde(default)]
	span: String,
}

#[derive(Clone, Debug, Deserialize)]
struct Log {
	level: String,
	message: String,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(content = "fields", rename_all = "kebab-case", tag = "type")]
enum Message {
	Diagnostic(Box<Diagnostic>),
	Log(Log),
	Summary(IgnoredAny),
}

impl Diagnostic {
	fn detail(&self) -> String {
		let owner = self
			.graph_list()
			.first()
			.filter(|graph| graph.parents.is_empty())
			.map(|graph| graph.krate.text());
		let label = self
			.labels
			.iter()
			.filter_map(|label| label.detail(owner.as_deref()));
		let chain = self
			.graph_list()
			.iter()
			.filter(|graph| !graph.parents.is_empty())
			.map(Graph::chain);
		let solution = self.notes.iter().filter(|note| note.starts_with(SOLUTION));
		solution
			.chain(self.requirement_list())
			.cloned()
			.chain(label)
			.chain(chain)
			.collect::<Vec<_>>()
			.join("\n")
	}

	fn finding(&self, config: Option<&PathBuf>) -> Finding {
		let base = Finding {
			code: self
				.advisory
				.as_ref()
				.map(|advisory| advisory.id.clone())
				.or_else(|| self.code.clone()),
			detail: Some(self.detail()),
			severity: Severity::from_word(&self.severity).unwrap_or_default(),
			..Finding::error(self.whole_message())
		};
		match (config, self.labels.first()) {
			(Some(path), Some(label)) if self.graphs.is_none() => Finding {
				column: label.column,
				line: label.line,
				path: Some(path.clone()),
				..base
			},
			_ => base,
		}
	}

	fn graph_list(&self) -> &[Graph] {
		self.graphs.as_deref().unwrap_or_default()
	}

	fn requirement_list(&self) -> impl Iterator<Item = &String> {
		self.notes
			.iter()
			.skip_while(|note| !note.ends_with(REQUIREMENT))
	}

	fn whole_message(&self) -> String {
		let message = self.message.trim_end_matches('.');
		let owner = self
			.graph_list()
			.first()
			.map(|graph| &graph.krate)
			.filter(|krate| self.advisory.is_some() || !krate.is_named_in(message))
			.map(|krate| format!("{krate}: ", krate = krate.text()));
		let subject = self
			.labels
			.first()
			.filter(|label| label.is_subject() && !message.contains(&label.span))
			.map(|label| format!(": {span}", span = label.span));
		format!(
			"{owner}{message}{subject}",
			owner = owner.unwrap_or_default(),
			subject = subject.unwrap_or_default(),
		)
	}
}

impl Graph {
	fn chain(&self) -> String {
		iter::successors(Some(self), |graph| graph.parents.first())
			.map(|graph| graph.krate.text())
			.collect::<Vec<_>>()
			.join(" <- ")
	}
}

impl Krate {
	fn is_named_in(&self, message: &str) -> bool {
		message
			.split(|character: char| {
				!character.is_alphanumeric() && character != '-' && character != '_'
			})
			.any(|word| word == self.name)
	}

	fn text(&self) -> String {
		let name = &self.name;
		let version = &self.version;
		format!("{name} {version}")
	}
}

impl Label {
	fn detail(&self, owner: Option<&str>) -> Option<String> {
		if self.message.is_empty() || !self.is_short() {
			return None;
		}
		let span = &self.span;
		let message = &self.message;
		Some(match (owner, self.line) {
			(Some(package), Some(line)) => {
				format!("{package} Cargo.toml:{line}: `{span}` {message}")
			}
			_ => format!("`{span}` {message}"),
		})
	}

	fn is_short(&self) -> bool {
		self.span.len() <= SUBJECT_LIMIT && !self.span.contains('\n') && !self.span.contains("://")
	}

	fn is_subject(&self) -> bool {
		self.is_short() && self.span.contains(char::is_alphanumeric)
	}
}

pub(crate) fn parse(output: Output<'_>) -> Parsed {
	let mut report = Report::default();
	report.text(output.stdout);
	let piece_list = piece_list::<Message>(output.stderr);
	let config = piece_list.iter().cloned().find_map(config_path);
	for piece in piece_list {
		match piece {
			Piece::Document(Message::Diagnostic(diagnostic)) => {
				let finding = diagnostic.finding(config.as_ref());
				report.describe_with(finding, &diagnostic.notes.join("\n"));
			}
			Piece::Document(Message::Log(log)) => read_log(&log, &mut report),
			Piece::Document(Message::Summary(_)) => {}
			Piece::Line(line) => report.line(line),
		}
	}
	report.finish()
}

fn config_path(piece: Piece<'_, Message>) -> Option<PathBuf> {
	let Piece::Document(Message::Log(log)) = piece else {
		return None;
	};
	let captures = CONFIG.capture(&log.message)?;
	group(&captures, "path").map(byte_text::path)
}

fn log_finding(message: &str) -> Finding {
	if let Some(captures) = CONFIG.capture(message) {
		let start = group(&captures, "start").unwrap_or_default();
		let end = group(&captures, "end").unwrap_or_default();
		return Finding {
			path: group(&captures, "path").map(byte_text::path),
			..Finding::error(format!("{start}{end}"))
		};
	}
	if let Some(block) = block_list(message, Margin::None)
		.iter()
		.find(|block| block.severity == Severity::Error)
	{
		return cargo_block::finding(block);
	}
	inline_error(message)
}

fn inline_error(message: &str) -> Finding {
	let error = message
		.find(HEADER)
		.and_then(|offset| message.get(offset..))
		.map(|error| error.trim_start_matches(HEADER))
		.map_or_else(String::new, |error| format!("{HEADER}{error}"));
	block_list(&error, Margin::None)
		.first()
		.map_or_else(|| Finding::error(message), cargo_block::finding)
}

fn read_log(log: &Log, report: &mut Report) {
	report.text(&log.message);
	if log.level == "ERROR" {
		report.add(log_finding(&log.message));
	}
}
