use std::path::PathBuf;

const BACKTRACE_NOTE: &str = "note: run with `RUST_BACKTRACE";
const BACKTRACE_START: &str = "stack backtrace:";
const NO_PANIC_NOTE: &str = "note: test did not panic as expected at ";
const PANIC_MARK: &str = " panicked at ";
const SNAPSHOT_MARK_LIST: [&str; 2] = ["\u{2502}-", "\u{2502}+"];
const SNAPSHOT_SOURCE: &str = "Source: ";
const THREAD_PREFIX: &str = "thread '";

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct Place {
	pub column: Option<u32>,
	pub line: u32,
	pub path: PathBuf,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(crate) struct PanicText {
	pub detail_list: Vec<String>,
	pub message: Option<String>,
	pub place_list: Vec<Place>,
}

#[derive(Clone, Debug)]
struct Panic<'output> {
	line_list: Vec<&'output str>,
	place: Option<Place>,
	thread: &'output str,
}

impl PanicText {
	pub(crate) fn read(output: &str, test: &str) -> Self {
		let panic_list = panic_list(output);
		let own = panic_list
			.iter()
			.rev()
			.find(|panic| panic.thread == test)
			.or_else(|| panic_list.last());
		let Some(panic) = own else {
			return Self::without_panic(output);
		};
		let snapshot_list = snapshot_line_list(output);
		let mut line_list = panic.line_list.iter().map(|line| (*line).to_owned());
		let message = line_list.next();
		Self {
			detail_list: line_list.chain(snapshot_list).collect(),
			message,
			place_list: panic
				.place
				.clone()
				.into_iter()
				.chain(snapshot_source(output))
				.chain(panic_list.iter().filter_map(|other| other.place.clone()))
				.collect(),
		}
	}

	fn without_panic(output: &str) -> Self {
		if let Some(rest) = output
			.lines()
			.find_map(|line| line.trim().strip_prefix(NO_PANIC_NOTE))
		{
			return Self {
				detail_list: Vec::new(),
				message: Some("it did not panic as expected".to_owned()),
				place_list: place(rest).into_iter().collect(),
			};
		}
		let mut line_list = output
			.lines()
			.skip_while(|line| !line.starts_with("Error: "))
			.take_while(|line| !line.trim().is_empty())
			.map(str::to_owned);
		Self {
			message: line_list.next(),
			detail_list: line_list.collect(),
			place_list: Vec::new(),
		}
	}
}

fn panic_list(output: &str) -> Vec<Panic<'_>> {
	let mut panic_list: Vec<Panic<'_>> = Vec::new();
	let mut is_open = false;
	for line in output.lines() {
		if let Some(panic) = panic_start(line) {
			panic_list.push(panic);
			is_open = true;
			continue;
		}
		is_open &= !line.starts_with(BACKTRACE_NOTE) && !line.starts_with(BACKTRACE_START);
		if let Some(panic) = panic_list
			.last_mut()
			.filter(|_| is_open && !line.trim().is_empty())
		{
			panic.line_list.push(line);
		}
	}
	panic_list
}

fn panic_start(line: &str) -> Option<Panic<'_>> {
	let (head, location) = line.split_once(PANIC_MARK)?;
	let thread = head.strip_prefix(THREAD_PREFIX)?.rsplit_once('\'')?.0;
	Some(Panic {
		line_list: Vec::new(),
		place: place(location.trim_end_matches(':')),
		thread,
	})
}

fn place(text: &str) -> Option<Place> {
	let (rest, last) = text.trim().rsplit_once(':')?;
	let last_number = last.parse().ok()?;
	let split = rest
		.rsplit_once(':')
		.and_then(|(path, line)| Some((path, line.parse().ok()?)));
	Some(match split {
		Some((path, line)) => Place {
			column: Some(last_number),
			line,
			path: path.into(),
		},
		None => Place {
			column: None,
			line: last_number,
			path: rest.into(),
		},
	})
}

fn snapshot_line_list(output: &str) -> Vec<String> {
	output
		.lines()
		.filter_map(|line| {
			SNAPSHOT_MARK_LIST
				.iter()
				.find_map(|mark| line.find(mark))
				.and_then(|at| line.get(at..))
				.and_then(|change| change.strip_prefix('\u{2502}'))
		})
		.map(str::to_owned)
		.collect()
}

fn snapshot_source(output: &str) -> Option<Place> {
	output
		.lines()
		.find_map(|line| line.strip_prefix(SNAPSHOT_SOURCE))
		.and_then(place)
}
