use crate::guess::collection::Collection;
use crate::guess::document_guess::DocumentReader;
use crate::guess::excerpt::Excerpt;
use crate::guess::folder_trail::FolderTrail;
use crate::guess::guess_result::Guess;
use crate::guess::line_reader::LineReader;
use crate::guess::resolver::Resolver;
use crate::{GuessRequest, ToolText};

#[must_use]
pub fn guess(text: &ToolText, request: GuessRequest<'_>) -> Guess {
	let output = text.output();
	let stream_list = [output.stdout, output.stderr];
	let mut trail = FolderTrail::default();
	for stream in stream_list {
		for part in Excerpt::of(vec![stream]).part_list {
			trail.read(part);
		}
	}
	let resolver = Resolver::new(request, trail);
	let mut collection = Collection::default();
	let mut lost = 0;
	let mut excerpt_list = Vec::new();
	for stream in stream_list {
		let mut reader = DocumentReader {
			collection: &mut collection,
			lost,
			resolver: &resolver,
		};
		let excerpt = Excerpt::of(reader.gap_list(stream));
		lost = reader.lost;
		collection.mark_cut(excerpt.is_cut);
		excerpt_list.push(excerpt);
	}
	let mut reader = LineReader::new(&mut collection, &resolver);
	for part in excerpt_list.iter().flat_map(|excerpt| &excerpt.part_list) {
		reader.read(part);
	}
	reader.finish();
	collection.finish(|path| resolver.twin_list(path))
}
