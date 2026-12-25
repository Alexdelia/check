use std::ffi::{OsStr, OsString};
use std::os::unix::ffi::{OsStrExt as _, OsStringExt as _};
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::known_path::KnownPath;
use crate::literal::Literal;
use crate::place::Place;

#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(transparent)]
pub(crate) struct Template {
	piece_list: Vec<Piece>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
enum Piece {
	Literal(Literal),
	Place(Place),
}

impl Piece {
	fn byte_list<'piece>(&'piece self, folder: &dyn Fn(Place) -> &'piece Path) -> &'piece [u8] {
		match self {
			Self::Literal(literal) => literal.as_ref(),
			Self::Place(place) => folder(*place).as_os_str().as_bytes(),
		}
	}
}

impl Template {
	pub(crate) fn filled<'folder>(
		&'folder self,
		folder: &dyn Fn(Place) -> &'folder Path,
	) -> OsString {
		OsString::from_vec(
			self.piece_list
				.iter()
				.map(|piece| piece.byte_list(folder))
				.collect::<Vec<_>>()
				.concat(),
		)
	}

	pub(crate) fn holds(&self, place: Place) -> bool {
		self.piece_list.contains(&Piece::Place(place))
	}

	pub(crate) fn of(value: &OsStr, known_list: &[KnownPath]) -> Self {
		let byte_list = value.as_bytes();
		let mut piece_list = Vec::new();
		let mut done = 0_usize;
		for position in 0..byte_list.len() {
			let found = (position >= done)
				.then(|| known_at(byte_list, position, known_list))
				.flatten();
			if let Some(known) = found {
				piece_list.extend(literal(byte_list.get(done..position)));
				piece_list.push(Piece::Place(known.place()));
				done = position.saturating_add(known.length());
			}
		}
		piece_list.extend(literal(byte_list.get(done..)));
		Self { piece_list }
	}
}

fn known_at<'known>(
	byte_list: &[u8],
	position: usize,
	known_list: &'known [KnownPath],
) -> Option<&'known KnownPath> {
	known_list
		.iter()
		.filter(|known| known.starts_at(byte_list, position))
		.max_by_key(|known| known.length())
}

fn literal(byte_list: Option<&[u8]>) -> Option<Piece> {
	byte_list
		.filter(|text| !text.is_empty())
		.map(|text| Piece::Literal(Literal::from(text)))
}
