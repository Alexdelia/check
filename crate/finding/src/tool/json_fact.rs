use crate::tool::json_draft::{Draft, DraftWeight, Inner, Place};
use crate::tool::json_key::Role;
use crate::tool::json_state::State;
use crate::tool::json_told::{Told, is_bad, is_clear};
use crate::{Finding, Severity};

const ERROR_RANK_LIST: &[u8] = &[10, 12];
const ID_LENGTH_LIMIT: usize = 24;
const STATE_RANK: u8 = 11;
const TEXT_RANK: u8 = 8;

#[derive(Clone, Debug, Default)]
pub(crate) enum Scalar {
	#[default]
	None,
	Number(u32),
	Text(String),
	Truth(bool),
}

#[derive(Clone, Debug, Default)]
pub(crate) struct Fact {
	code: Option<String>,
	column: Option<u32>,
	first: Option<u32>,
	has_offset: bool,
	id: Option<String>,
	is_secondary: bool,
	line: Option<u32>,
	link: Option<String>,
	message: Option<(u8, String)>,
	path_list: Vec<Place>,
	severity: Option<Severity>,
	state: Option<State>,
	told: Told,
	zero_based: Option<u32>,
}

impl Fact {
	fn add_message(&mut self, rank: u8, text: String) {
		if !text.trim().is_empty() && self.message.as_ref().is_none_or(|known| rank < known.0) {
			self.message = Some((rank, text));
		}
	}

	pub(crate) fn add_nested(&mut self, role: Role, nested: Self) {
		if role.is_place() {
			let first = nested.first.filter(|_| role == Role::LineRange);
			self.line = self.line.or(nested.line).or(first);
			self.column = self.column.or(nested.column);
			self.path_list.extend(nested.path_list);
			return;
		}
		let is_failed = nested.state == Some(State::Failed);
		if let Some(message) = nested.message {
			self.add_nested_message(role, message, is_failed);
		}
		if role == Role::State {
			self.state = State::worse(self.state, nested.state);
		}
		self.told.is_failed |= is_failed;
		let id = nested.id.filter(|_| role == Role::Code);
		self.told.code = self.told.code.take().or(nested.code).or(id);
		self.told.column = self.told.column.or(nested.column);
		self.told.line = self.told.line.or(nested.line);
		self.told.severity = Severity::stronger(self.told.severity, nested.severity);
	}

	fn add_nested_message(&mut self, role: Role, message: (u8, String), is_failed: bool) {
		if let Role::Message(rank) = role {
			return self.add_message(rank, message.1);
		}
		if role == Role::State {
			return self.add_message(STATE_RANK, message.1);
		}
		if self.told.message.is_none() && (is_failed || message.0 != STATE_RANK) {
			self.told.message = Some(message);
		}
	}

	fn add_number(&mut self, role: Role, number: u32) {
		if role == Role::Character {
			self.zero_based = Some(number);
		}
		if role == Role::Column {
			self.column = self.column.or(Some(number));
		}
		if role == Role::Line {
			self.line = self.line.or(Some(number));
		}
		if matches!(role, Role::Place | Role::Start) {
			self.first = self.first.or(Some(number));
		}
		self.has_offset |= role == Role::Start;
	}

	pub(crate) fn add_scalar(&mut self, role: Role, scalar: Scalar) {
		match scalar {
			Scalar::None => {}
			Scalar::Number(number) => self.add_number(role, number),
			Scalar::Text(text) => self.add_text(role, text),
			Scalar::Truth(is_true) => {
				self.is_secondary |= role == Role::Primary && !is_true;
				if role == Role::State {
					self.add_state_text(if is_true { "passed" } else { "failed" }.to_owned());
				}
			}
		}
	}

	fn add_state_text(&mut self, text: String) {
		let state = State::of(&text);
		self.state = State::worse(self.state, state);
		if state != Some(State::Passed) {
			self.add_message(STATE_RANK, text);
		}
	}

	fn add_text(&mut self, role: Role, text: String) {
		match role {
			Role::CheckName(rank) if text.contains(char::is_whitespace) => {
				self.add_message(rank, text);
			}
			Role::CheckName(_) | Role::Code if !text.contains(char::is_whitespace) => {
				self.code = self.code.take().or(Some(text));
			}
			Role::Column | Role::Line => {
				if let Ok(number) = text.parse() {
					self.add_number(role, number);
				}
			}
			Role::File => self.path_list.push(Place::named(text)),
			Role::Id if text.len() <= ID_LENGTH_LIMIT && !text.contains(char::is_whitespace) => {
				self.id = Some(text);
			}
			Role::Link => self.link = Some(text),
			Role::Message(rank) => self.add_message(rank, text),
			Role::Name | Role::PlaceOrName => self.path_list.push(Place::other(text)),
			Role::Severity => {
				self.severity = Severity::stronger(self.severity, Severity::from_long_word(&text));
			}
			Role::State => self.add_state_text(text),
			Role::Target => self.path_list.push(Place::target(text)),
			Role::Catalog
			| Role::Character
			| Role::CheckName(_)
			| Role::Code
			| Role::Id
			| Role::Keyed
			| Role::LineRange
			| Role::None
			| Role::Place
			| Role::Primary
			| Role::Reported
			| Role::Start => {}
		}
	}

	pub(crate) fn draft(&self, inner: Inner) -> Option<Draft> {
		if self.is_passed() {
			return None;
		}
		let is_named = self.path_list.iter().any(|place| place.is_named);
		let is_placed = self.path_list.iter().any(Place::is_certain);
		let own = self.own_message();
		let message = own.or_else(|| self.told.clear_message(is_placed && self.line.is_some()));
		let weight = match message {
			None if self.line.is_some() && is_placed && inner.is_empty => DraftWeight::Bare,
			Some(_) if self.line.or(self.told.line).is_some() => DraftWeight::Whole,
			Some(_) if is_named && inner.is_empty => DraftWeight::Whole,
			Some((rank, _)) if own.is_some() && !inner.has_error && self.is_bad(*rank) => {
				if *rank == STATE_RANK {
					DraftWeight::State
				} else {
					DraftWeight::Loose
				}
			}
			None | Some(_) => return None,
		};
		let text = message.map_or("", |(_, text)| text);
		let named = self
			.name()
			.filter(|_| weight == DraftWeight::State)
			.map_or_else(|| text.to_owned(), |name| format!("{name}: {text}"));
		Some(Draft {
			finding: self.finding(&named),
			is_open: true,
			is_secondary: self.is_secondary,
			place_list: self.path_list.clone(),
			weight,
		})
	}

	fn finding(&self, message: &str) -> Finding {
		let linked = self
			.link
			.as_ref()
			.filter(|_| !message.is_empty())
			.map(|link| format!("{link}: {message}"));
		let code = self.code.as_ref().or(self.told.code.as_ref());
		let failed = (self.state == Some(State::Failed)).then_some(Severity::Error);
		let (line, column) = if self.line.is_some() {
			(self.line, self.column)
		} else {
			(self.told.line, self.told.column)
		};
		Finding {
			code: code.or(self.id.as_ref()).cloned(),
			column: column.filter(|number| *number > 0),
			line: line.filter(|number| *number > 0),
			severity: Severity::stronger(self.severity.or(self.told.severity), failed)
				.unwrap_or_default(),
			..Finding::error(linked.unwrap_or_else(|| message.to_owned()))
		}
	}

	fn is_bad(&self, rank: u8) -> bool {
		self.state == Some(State::Failed)
			|| ERROR_RANK_LIST.contains(&rank)
			|| is_bad(self.severity.or(self.told.severity))
	}

	pub(crate) fn is_harmless(&self) -> bool {
		self.is_passed() || self.severity == Some(Severity::Info)
	}

	pub(crate) fn is_passed(&self) -> bool {
		self.state == Some(State::Passed)
	}

	pub(crate) fn is_unclear(&self) -> bool {
		let has_message = self
			.message
			.as_ref()
			.is_some_and(|(rank, _)| is_clear(*rank));
		has_message && !self.is_harmless()
	}

	pub(crate) fn item(&self) -> Option<Finding> {
		let (_, message) = self.message.as_ref().filter(|_| !self.is_harmless())?;
		Some(self.finding(message))
	}

	fn name(&self) -> Option<&str> {
		self.path_list
			.iter()
			.find(|place| !place.is_certain())
			.map(|place| &*place.text)
	}

	fn own_message(&self) -> Option<&(u8, String)> {
		self.message.as_ref().filter(|(rank, _)| {
			*rank != STATE_RANK || self.line.is_some() || self.state == Some(State::Failed)
		})
	}

	pub(crate) fn path_list(&self) -> &[Place] {
		&self.path_list
	}

	pub(crate) fn remark(&self) -> Option<Finding> {
		let has_place = self.line.is_some() || self.path_list.iter().any(|place| place.is_named);
		let (_, message) = self.message.as_ref().filter(|(rank, _)| {
			!has_place && !self.is_passed() && !matches!(*rank, STATE_RANK | TEXT_RANK)
		})?;
		Some(self.finding(message))
	}

	pub(crate) fn settle(&mut self) {
		let character = self.zero_based.take();
		if character.is_some() {
			self.column = character;
		}
		if character.is_some() || self.has_offset {
			self.line = self.line.map(|line| line.saturating_add(1));
			self.column = self.column.map(|column| column.saturating_add(1));
		}
		self.has_offset = false;
		self.path_list.sort_by_key(|place| !place.is_named);
	}
}
