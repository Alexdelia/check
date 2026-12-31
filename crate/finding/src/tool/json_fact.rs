use std::rc::Rc;

use crate::tool::json_key::Role;
use crate::{Finding, Severity};

const PASSED_LIST: &[&str] = &["ok", "pass", "passed", "skipped", "success"];
const STATE_RANK: u8 = 8;
const TEXT_RANK: u8 = 5;

#[derive(Clone, Debug)]
pub(crate) struct Draft {
	pub finding: Finding,
	pub is_bare: bool,
	pub is_secondary: bool,
	pub place_list: Vec<Place>,
}

#[derive(Clone, Debug)]
pub(crate) struct Place {
	pub is_named: bool,
	pub text: Rc<str>,
}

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
	has_offset: bool,
	is_passed: bool,
	is_secondary: bool,
	line: Option<u32>,
	link: Option<String>,
	message: Option<(u8, String)>,
	path_list: Vec<Place>,
	severity: Option<Severity>,
	told: Told,
	zero_based: Option<u32>,
}

#[derive(Clone, Debug, Default)]
struct Told {
	code: Option<String>,
	message: Option<String>,
	severity: Option<Severity>,
}

impl Draft {
	pub(crate) fn add_place_list(&mut self, place_list: &[Place], limit: usize) {
		let room = limit.saturating_sub(self.place_list.len());
		self.place_list
			.extend(place_list.iter().take(room).cloned());
	}
}

impl Fact {
	fn add_message(&mut self, rank: u8, text: String) {
		if !text.trim().is_empty() && self.message.as_ref().is_none_or(|known| rank < known.0) {
			self.message = Some((rank, text));
		}
	}

	pub(crate) fn add_nested(&mut self, role: Role, nested: Self) {
		if role.is_place() {
			self.line = self.line.or(nested.line);
			self.column = self.column.or(nested.column);
			self.path_list.extend(nested.path_list);
			return;
		}
		let rank = if let Role::Message(known) = role {
			Some(known)
		} else {
			(role == Role::State).then_some(STATE_RANK)
		};
		let message = nested.message.map(|(_, text)| text);
		let told = match (rank, message) {
			(Some(known), Some(text)) => {
				self.add_message(known, text);
				None
			}
			(_, other) => other,
		};
		self.told.code = self.told.code.take().or(nested.code);
		self.told.message = self.told.message.take().or(told);
		self.told.severity = self.told.severity.or(nested.severity);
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
		self.has_offset |= role == Role::Start;
	}

	pub(crate) fn add_scalar(&mut self, role: Role, scalar: Scalar) {
		match scalar {
			Scalar::None => {}
			Scalar::Number(number) => self.add_number(role, number),
			Scalar::Text(text) => self.add_text(role, text),
			Scalar::Truth(is_true) => self.is_secondary |= role == Role::Primary && !is_true,
		}
	}

	fn add_text(&mut self, role: Role, text: String) {
		match role {
			Role::Code => {
				self.code = self
					.code
					.take()
					.or_else(|| (!text.contains(char::is_whitespace)).then_some(text));
			}
			Role::Column | Role::Line => {
				if let Ok(number) = text.parse() {
					self.add_number(role, number);
				}
			}
			Role::File | Role::Name | Role::PlaceOrName => self.path_list.push(Place {
				is_named: role == Role::File,
				text: Rc::from(text),
			}),
			Role::Link => self.link = Some(text),
			Role::Message(rank) => self.add_message(rank, text),
			Role::Severity => {
				self.severity = self.severity.or_else(|| Severity::from_long_word(&text));
			}
			Role::State if PASSED_LIST.contains(&text.to_ascii_lowercase().as_str()) => {
				self.is_passed = true;
			}
			Role::State => self.add_message(STATE_RANK, text),
			Role::Character | Role::None | Role::Place | Role::Primary | Role::Start => {}
		}
	}

	pub(crate) fn adopt(&self, draft_list: &mut Vec<Draft>) -> bool {
		let has_place = self.line.is_some() || self.path_list.iter().any(|place| place.is_named);
		let Some((rank, message)) = self.message.as_ref().filter(|_| !has_place) else {
			return false;
		};
		if !is_strong(*rank) || !draft_list.iter().any(|draft| draft.is_bare) {
			return false;
		}
		let has_primary = draft_list
			.iter()
			.any(|draft| draft.is_bare && !draft.is_secondary);
		draft_list.retain(|draft| !(draft.is_bare && draft.is_secondary && has_primary));
		for draft in draft_list.iter_mut().filter(|draft| draft.is_bare) {
			draft.is_bare = false;
			draft.finding = Finding {
				column: draft.finding.column,
				line: draft.finding.line,
				..self.finding(message)
			};
		}
		true
	}

	pub(crate) fn draft(&self, has_inner: bool) -> Option<Draft> {
		let is_named = self.path_list.iter().any(|place| place.is_named);
		let is_placed = self.path_list.iter().any(Place::is_certain);
		let own = self.message.as_ref();
		let told = self
			.told
			.message
			.as_ref()
			.filter(|_| is_placed && self.line.is_some());
		let message = own.map(|(_, text)| text).or(told);
		let is_strong = own.is_some_and(|(rank, _)| is_strong(*rank));
		let is_finding = match (self.line, message) {
			(Some(_), Some(_)) => true,
			(Some(_), None) => is_placed && !self.is_passed && !has_inner,
			(None, _) => is_named && is_strong && !has_inner,
		};
		is_finding.then(|| Draft {
			finding: self.finding(message.map_or("", String::as_str)),
			is_bare: message.is_none(),
			is_secondary: self.is_secondary,
			place_list: self.path_list.clone(),
		})
	}

	fn finding(&self, message: &str) -> Finding {
		let linked = self
			.link
			.as_ref()
			.filter(|_| !message.is_empty())
			.map(|link| format!("{link}: {message}"));
		Finding {
			code: self.code.clone().or_else(|| self.told.code.clone()),
			column: self.column.filter(|column| *column > 0),
			line: self.line.filter(|line| *line > 0),
			severity: self.severity.or(self.told.severity).unwrap_or_default(),
			..Finding::error(linked.unwrap_or_else(|| message.to_owned()))
		}
	}

	pub(crate) fn path_list(&self) -> &[Place] {
		&self.path_list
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

impl Place {
	fn is_certain(&self) -> bool {
		self.is_named || self.text.contains('/')
	}
}

const fn is_strong(rank: u8) -> bool {
	!matches!(rank, STATE_RANK | TEXT_RANK)
}
