use std::iter::{once, repeat_n};

use ui::{Fragment, Joint, Piece, Plain, Serializer as _, StyledLine, THEME, Tone};

const GAP: usize = 2;

#[derive(Clone, Debug)]
pub(crate) struct Cell {
	fragment: Fragment,
	width: usize,
}

impl Cell {
	pub(crate) fn new(fragment: Fragment) -> Self {
		let line = StyledLine {
			piece_list: vec![Piece::Fragment(fragment.clone())],
			tone: Tone::Normal,
		};
		Self {
			fragment,
			width: Plain::new(&THEME).line(&line).chars().count(),
		}
	}
}

pub(crate) fn line_list(row_list: &[Vec<Cell>]) -> Vec<StyledLine> {
	let width_list = width_list(row_list);
	row_list
		.iter()
		.map(|row| StyledLine {
			piece_list: aligned(row, &width_list),
			tone: Tone::Normal,
		})
		.collect()
}

fn aligned(row: &[Cell], width_list: &[usize]) -> Vec<Piece> {
	row.iter()
		.zip(width_list)
		.zip((0..row.len()).rev())
		.flat_map(|((cell, &width), left)| {
			let padding = if left == 0 {
				0
			} else {
				width.saturating_sub(cell.width).saturating_add(GAP)
			};
			once(Piece::Fragment(cell.fragment.clone()))
				.chain(repeat_n(Piece::Joint(Joint::Space), padding))
		})
		.collect()
}

fn width_list(row_list: &[Vec<Cell>]) -> Vec<usize> {
	let count = row_list.iter().map(Vec::len).max().unwrap_or_default();
	(0..count)
		.map(|column| {
			row_list
				.iter()
				.filter_map(|row| row.get(column))
				.map(|cell| cell.width)
				.max()
				.unwrap_or_default()
		})
		.collect()
}
