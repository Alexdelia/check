use std::io;
use std::sync::Arc;

use capture::{Captured, LocalFuture, on_thread};
use finding::{
	Guess, GuessRequest, Parsed, Parser, ProjectFile, ToolText, Unread, guess, leftover, unread,
};

use crate::call_place::CallPlace;

const INLINE_BYTE_LIMIT: usize = 64 * 1024;

#[derive(Debug, Default)]
pub(crate) struct Reading {
	pub guess: Arc<Guess>,
	pub leftover: Option<String>,
	pub parsed: Parsed,
	pub unread: Option<Unread>,
}

pub(crate) struct ReadingRequest<'run> {
	pub captured: Captured,
	pub is_unit: bool,
	pub parser: &'run Parser,
	pub passed: Option<bool>,
	pub place: &'run CallPlace,
	pub project_file: &'run ProjectFile,
}

impl ReadingRequest<'_> {
	pub(crate) fn read(self) -> LocalFuture<'static, io::Result<Reading>> {
		let (stderr, stdout) = (self.captured.stderr, self.captured.stdout);
		let size = stdout.len().saturating_add(stderr.len());
		let (parser, passed) = (self.parser.clone(), self.passed);
		let asks_leftover = self.is_unit && passed == Some(false);
		let (root, folder) = (self.place.root.clone(), self.place.folder.clone());
		let project_file = self.project_file.clone();
		let work = move || {
			let text = ToolText::new(stdout, stderr);
			let is_guess = parser == Parser::Guess;
			let found = if is_guess && passed == Some(false) {
				guess(
					&text,
					GuessRequest {
						folder: &folder,
						project_file: &project_file,
						root: &root,
					},
				)
			} else {
				Guess::default()
			};
			let unread = (is_guess && passed == Some(true))
				.then(|| unread(&text))
				.flatten();
			let first_leftover = asks_leftover.then(|| leftover(&parser, &text)).flatten();
			let located = parser.read(text).located(&root, &folder);
			Reading {
				guess: Arc::new(found),
				leftover: first_leftover,
				parsed: if parser == Parser::Tap {
					located.without_missing_place(&root)
				} else {
					located
				},
				unread,
			}
		};
		Box::pin(async move {
			if size <= INLINE_BYTE_LIMIT {
				Ok(work())
			} else {
				on_thread(work).await
			}
		})
	}
}
