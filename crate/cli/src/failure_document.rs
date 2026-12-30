use serde::Serialize;
use serde_json::{Value, json};
use ui::{Piece, Plain, Prose, Serializer as _, StyledLine, Theme, Tone};

use crate::failure::{Failure, Place};

pub(crate) const VERSION: u32 = 1;

#[derive(Debug, Serialize)]
struct ErrorField {
	column: Option<u32>,
	help: Option<String>,
	line: Option<u32>,
	message: String,
	path: Option<String>,
}

pub(crate) fn failure_document(failure: &Failure, theme: &'static Theme) -> Value {
	let place = failure.place.as_ref();
	let error = ErrorField {
		column: place.and_then(|found| found.column),
		help: failure.help.as_ref().map(|help| plain_text(help, theme)),
		line: place.and_then(|found| found.line),
		message: failure.message.clone(),
		path: place.map(path_text),
	};
	json!({
		"version": VERSION,
		"passed": false,
		"run_dir": null,
		"duration_ms": 0_u32,
		"target": null,
		"base": null,
		"touched": 0_u32,
		"fixed": [],
		"check": [],
		"config": null,
		"warning": [],
		"error": error,
	})
}

fn path_text(place: &Place) -> String {
	place.path.display().to_string()
}

fn plain_text(prose: &Prose, theme: &'static Theme) -> String {
	Plain::new(theme).line(&StyledLine {
		piece_list: vec![Piece::Prose(prose.clone())],
		tone: Tone::Normal,
	})
}
