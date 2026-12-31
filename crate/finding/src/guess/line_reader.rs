use std::sync::LazyLock;

use crate::guess::anchor::Anchor;
use crate::guess::block::Block;
use crate::guess::collection::Collection;
use crate::guess::file_search::{Hit, hit_list};
use crate::guess::header::Header;
use crate::guess::line_message::{diagnostic, is_telling};
use crate::guess::line_tone::{is_chatter, is_command, is_fine_place};
use crate::guess::mention::{Mention, Weight, mention};
use crate::guess::page::{Page, indent};
use crate::guess::place_message::{PlaceText, place_message};
use crate::guess::placed_hit::{PlacedHit, placed};
use crate::guess::resolver::{Known, Resolver};
use crate::guess::tap::{TapBlock, TapResult};
use crate::guess::test_report::{dart_failure, pytest_failure, repeated_end};
use crate::guess::trace_group::trace;
use crate::matcher::Matcher;
use crate::tool::github::Annotation;
use crate::{Finding, Severity, byte_text};

const DETAIL_LIMIT: usize = 6;
const NOTE_LIST: &[&str] = &["help", "note"];

static INCLUDED: LazyLock<Matcher> =
	LazyLock::new(|| Matcher::new(r"^(?:In file included|\s+) *from \S.*:[0-9]+(?::[0-9]+)?[,:]$"));
static MAKE_END: LazyLock<Matcher> =
	LazyLock::new(|| Matcher::new(r"^\S*make(?:\[[0-9]+\])?: \*\*\* "));
static UNPLACED: LazyLock<Matcher> =
	LazyLock::new(|| Matcher::new(r"^\s*[^\s:][^:]*\.[A-Za-z]\w*(?::[0-9]+){1,2}:?\s+\S"));

pub(crate) struct LineReader<'read, 'run> {
	collection: &'read mut Collection,
	header: Option<Header<'run>>,
	mention_list: Vec<Mention<'run>>,
	resolver: &'read Resolver<'run>,
}

impl<'read, 'run> LineReader<'read, 'run> {
	fn add(&mut self, known: Known<'run>, anchor: Anchor, text: PlaceText<'_>) {
		let told = diagnostic(&text.message);
		let is_note =
			told.code.is_none() && told.word.is_some_and(|word| NOTE_LIST.contains(&word));
		let finding = Finding {
			code: told.code.or(text.code).map(ToOwned::to_owned),
			column: anchor.column,
			detail: text.detail,
			line: anchor.line,
			severity: told.severity.or(text.severity).unwrap_or_default(),
			..Finding::error(told.message)
		};
		let note = finding.clone().at(byte_text::path(known.path));
		if !(is_note && self.collection.add_note(&note)) {
			self.collection.add(known, finding);
		}
	}

	fn add_block(&mut self, block: Block<'run, '_>) -> usize {
		if let Some((frame, text)) = block.place {
			self.add(frame.known, frame.anchor, text);
		}
		block.end
	}

	fn deeper_list<'text>(&self, page: &Page<'text>, position: usize) -> Vec<&'text str> {
		let limit = indent(page.line(position));
		page.below(position)
			.take(DETAIL_LIMIT)
			.take_while(|below| {
				let line = page.line(*below);
				indent(line) > limit
					&& is_telling(line)
					&& !page.is_read(*below)
					&& !page.is_code(*below)
					&& hit_list(self.resolver, line).is_empty()
			})
			.map(|below| page.mark(below).trim())
			.collect()
	}

	pub(crate) fn finish(self) {
		for mention in self.mention_list {
			let has_path = self.collection.has_path(mention.known.path);
			match mention.weight {
				Weight::Bad if !has_path => {
					if mention.is_difference {
						self.collection.mark_partial();
					}
					self.collection.add(mention.known, mention.finding());
				}
				Weight::Plain if !has_path => self.collection.leave_out_path(mention.known),
				Weight::Bad | Weight::Plain | Weight::Progress => {}
			}
		}
	}

	pub(crate) const fn new(
		collection: &'read mut Collection,
		resolver: &'read Resolver<'run>,
	) -> Self {
		Self {
			collection,
			header: None,
			mention_list: Vec::new(),
			resolver,
		}
	}

	pub(crate) fn read(&mut self, text: &str) {
		self.header = None;
		self.resolver.start();
		let page = Page::new(text);
		let mut position = 0;
		while position < page.len() {
			position = self.read_block(&page, position).unwrap_or_else(|| {
				if !page.is_read(position) {
					self.read_line(&page, position);
				}
				position.saturating_add(1)
			});
		}
		if page.tells_more() {
			self.collection.mark_partial();
		}
	}

	fn read_annotation(&mut self, line: &str) -> bool {
		let Some(annotation) = Annotation::read(line) else {
			return false;
		};
		let finding = annotation.finding();
		let Some(address) = finding.path.as_deref().map(byte_text::of_path) else {
			return false;
		};
		match self.resolver.path(&address) {
			Some(known) if finding.severity == Severity::Info => {
				self.collection.add_aside(known, finding);
			}
			Some(known) => self.collection.add(known, finding),
			None if finding.severity == Severity::Info => {}
			None => self.collection.leave_out(),
		}
		true
	}

	fn read_block(&mut self, page: &Page<'_>, start: usize) -> Option<usize> {
		if let Some(tap) = TapBlock::read(page, self.resolver, start) {
			match tap.result {
				TapResult::Fine => {}
				TapResult::Placed(known, finding) => self.collection.add(known, finding),
				TapResult::Unplaced => self.collection.leave_out(),
			}
			return Some(tap.end);
		}
		let has_finding = !self.collection.is_empty();
		if has_finding && let Some(end) = repeated_end(page, start) {
			return Some(end);
		}
		let block = pytest_failure(page, self.resolver, start)
			.or_else(|| dart_failure(page, self.resolver, start))
			.or_else(|| trace(page, self.resolver, start, has_finding))?;
		Some(self.add_block(block))
	}

	fn read_headed(&mut self, page: &Page<'_>, position: usize) -> bool {
		let Some(header) = self.header.as_mut() else {
			return false;
		};
		let Some(found) = header.read(page, position) else {
			if header
				.indent
				.is_some_and(|limit| indent(page.line(position)) <= limit)
			{
				self.header = None;
			}
			return false;
		};
		header.is_used = true;
		let known = header.known;
		let anchor = Anchor {
			column: found.column,
			end: 0,
			line: found.line,
			start: 0,
		};
		self.add(known, anchor, PlaceText::of(&found.message));
		true
	}

	fn read_line(&mut self, page: &Page<'_>, position: usize) {
		let line = page.line(position);
		if line.trim().is_empty() {
			self.header = self.header.filter(|header| !header.is_used);
			return;
		}
		if self.resolver.follow(line) || is_include(line) || self.read_annotation(line) {
			let _: &str = page.mark(position);
			return;
		}
		if page.is_code(position) && !line.starts_with("L:") {
			return;
		}
		let is_inside = self.resolver.stand_at_level_of(line);
		let hit_list: Vec<Hit<'run>> = hit_list(self.resolver, line);
		if is_inside {
			self.resolver.step_back();
		}
		if let Some(found) =
			placed(line, &hit_list).filter(|_| !is_chatter(line) || MAKE_END.fits(line))
		{
			self.read_placed(page, position, &found);
		} else if hit_list.is_empty() {
			if !self.read_headed(page, position) && line.contains('.') && UNPLACED.fits(line) {
				let _: &str = page.mark(position);
				self.collection.leave_out();
			}
		} else {
			self.read_mention(page, position, &hit_list);
		}
	}

	fn read_mention(&mut self, page: &Page<'_>, position: usize, hit_list: &[Hit<'run>]) {
		let Some(found) = mention(page, position, hit_list) else {
			return;
		};
		let line = page.line(position);
		let is_last = line.trim_end().ends_with(found.known.path) || found.is_alone;
		let owns_deeper = found.is_alone && line.trim_end().ends_with(':');
		if found.is_alone || line.starts_with("== [") || is_last {
			self.header = Some(Header {
				indent: owns_deeper.then(|| indent(line)),
				is_used: false,
				known: found.known,
			});
		}
		if !(found.weight == Weight::Bad && self.collection.has_path(found.known.path)) {
			let _: &str = page.mark(position);
		}
		self.mention_list.push(found);
	}

	fn read_placed(&mut self, page: &Page<'_>, position: usize, found: &PlacedHit<'run>) {
		let line = page.line(position);
		let lead = line.get(..found.hit.start).unwrap_or_default();
		let rest = line.get(found.anchor.end..).unwrap_or_default();
		if is_command(line) || is_fine_place(lead, rest) {
			let _: &str = page.mark(position);
			return;
		}
		if self.collection.is_full() {
			let _: &str = page.mark(position);
			return self.collection.leave_out();
		}
		let mut text = place_message(page, position, found.hit, found.anchor);
		if text.detail.is_none() {
			text = text.detailed(&self.deeper_list(page, position));
		}
		if MAKE_END.fits(line) {
			let finding = Finding {
				line: found.anchor.line,
				..Finding::error(text.message)
			};
			return self.collection.add_sequel(found.hit.known, finding);
		}
		self.add(found.hit.known, found.anchor, text);
	}
}

fn is_include(line: &str) -> bool {
	line.contains("from ") && INCLUDED.fits(line)
}
