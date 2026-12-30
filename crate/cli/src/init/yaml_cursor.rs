use super::yaml_block::indent_of;
use super::yaml_scalar::is_item;

const COMMENT: char = '#';
const DIRECTIVE: char = '%';
const DOCUMENT_END: &str = "...";
const DOCUMENT_START: &str = "---";

#[derive(Clone, Copy, Debug)]
pub(super) struct Cursor<'text> {
	position: usize,
	text: &'text str,
}

impl<'text> Cursor<'text> {
	pub(super) fn advance(&mut self, size: usize) {
		self.position = self.position.saturating_add(size).min(self.text.len());
	}

	fn before(&self) -> &'text str {
		self.text.get(..self.position).unwrap_or_default()
	}

	pub(super) fn column(&self) -> usize {
		let before = self.before();
		let line = before.rsplit_once('\n').map_or(before, |(_, line)| line);
		line.chars().count()
	}

	pub(super) fn is_blank(&self) -> bool {
		let rest = self.line().trim_start();
		rest.is_empty() || rest.starts_with(COMMENT)
	}

	fn is_document_start(&self) -> bool {
		self.line()
			.strip_prefix(DOCUMENT_START)
			.is_some_and(|rest| rest.is_empty() || rest.starts_with(' '))
	}

	pub(super) const fn is_end(&self) -> bool {
		self.position >= self.text.len()
	}

	pub(super) fn line(&self) -> &'text str {
		self.rest().lines().next().unwrap_or_default().trim_end()
	}

	pub(super) const fn new(text: &'text str) -> Self {
		Self { position: 0, text }
	}

	pub(super) fn number(&self) -> usize {
		self.before().matches('\n').count().saturating_add(1)
	}

	pub(super) fn rest(&self) -> &'text str {
		self.text.get(self.position..).unwrap_or_default()
	}

	pub(super) fn skip_below(&mut self, indent: usize, with_item_beside: bool) {
		self.skip_line();
		while !self.is_end() {
			let line = self.line();
			let own = indent_of(line);
			let is_beside = with_item_beside && own == indent && is_item(line.trim_start());
			if !line.trim().is_empty() && own <= indent && !is_beside {
				break;
			}
			self.skip_line();
		}
	}

	pub(super) fn skip_blank(&mut self) {
		while !self.is_end() {
			let rest = self.rest();
			let is_line_start = self.column() == 0;
			if rest.starts_with(char::is_whitespace) {
				self.advance(rest.len().saturating_sub(rest.trim_start().len()));
			} else if rest.starts_with(COMMENT) || (is_line_start && rest.starts_with(DIRECTIVE)) {
				self.skip_line();
			} else if is_line_start && self.line() == DOCUMENT_END {
				self.position = self.text.len();
			} else if is_line_start && self.is_document_start() {
				self.advance(DOCUMENT_START.len());
			} else {
				break;
			}
		}
	}

	pub(super) fn skip_line(&mut self) {
		let rest = self.rest();
		self.advance(
			rest.find('\n')
				.map_or(rest.len(), |end| end.saturating_add(1)),
		);
	}

	pub(super) fn skip_space(&mut self) {
		let rest = self.rest();
		self.advance(
			rest.len()
				.saturating_sub(rest.trim_start_matches([' ', '\t']).len()),
		);
	}

	pub(super) fn unread(&self) -> String {
		let line = self.text.lines().nth(self.number().saturating_sub(1));
		format!(
			"line {number} is not understood: {text}",
			number = self.number(),
			text = line.unwrap_or_default().trim()
		)
	}

	pub(super) fn until(&self, end: &Self) -> &'text str {
		self.text
			.get(self.position..end.position)
			.unwrap_or_default()
	}
}
