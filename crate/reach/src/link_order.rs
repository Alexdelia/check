use std::ffi::OsStr;
use std::iter;
use std::os::unix::ffi::OsStrExt as _;
use std::path::Path;

use once::KeyEncoder;

use crate::linker_option::is_library_switch;
use crate::{Link, LinkInput, Undecided};

const CRATE_EXTENSION: &str = "rlib";
const HASH_MARK: u8 = b'-';
const LIBRARY_OPTION: &[u8] = b"-l";

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Run {
	Crate,
	Object,
}

enum Step<'link> {
	Argument(&'link OsStr),
	Input(&'link LinkInput),
	Run(Run),
}

pub(crate) fn foreign_count_list(link: &Link) -> Vec<usize> {
	let mut count = 0_usize;
	let mut found = Vec::with_capacity(link.input_list.len());
	for step in joined_step_list(link) {
		let is_foreign = match step {
			Step::Argument(argument) => is_unfound(link, argument),
			Step::Input(LinkInput::Archive(_) | LinkInput::Object(_)) => {
				found.push(count);
				false
			}
			Step::Input(LinkInput::Shared(_)) => true,
			Step::Input(LinkInput::NameFile(_) | LinkInput::Toolchain(_)) | Step::Run(_) => false,
		};
		count = count.saturating_add(usize::from(is_foreign));
	}
	found
}

pub(crate) fn push_link(encoder: &mut KeyEncoder, link: &Link) -> Result<(), Undecided> {
	let mut found = step_list(link, &[Run::Crate, Run::Object]);
	let crate_run = found
		.iter()
		.filter(|step| matches!(step, Step::Run(Run::Crate)));
	if crate_run.count() > 1 {
		found = step_list(link, &[Run::Object]);
	}
	encoder.push_count(found.len());
	for step in found {
		match step {
			Step::Argument(argument) => {
				encoder.push_text("argument");
				encoder.push_byte_list(argument.as_bytes());
			}
			Step::Input(input) => push_input(encoder, link, input)?,
			Step::Run(run) => encoder.push_text(match run {
				Run::Crate => "crates",
				Run::Object => "objects",
			}),
		}
	}
	Ok(())
}

fn file_name(path: &Path) -> &[u8] {
	path.file_name().map_or(&[], OsStr::as_bytes)
}

fn is_crate(path: &Path) -> bool {
	path.extension()
		.is_some_and(|extension| extension == CRATE_EXTENSION)
}

fn is_unfound(link: &Link, argument: &OsStr) -> bool {
	argument
		.as_bytes()
		.strip_prefix(LIBRARY_OPTION)
		.is_some_and(|name| {
			link.unfound_list
				.iter()
				.any(|known| known.as_bytes() == name)
		})
}

fn joined_step_list(link: &Link) -> impl Iterator<Item = Step<'_>> {
	let place_list = link.place_list.iter().copied().chain(iter::repeat(0));
	let mut next = 0;
	let mut found = Vec::with_capacity(link.argument_list.len());
	for (argument, place) in link.argument_list.iter().zip(place_list) {
		let before = link.input_list.get(next..place).unwrap_or(&[]);
		next = next.max(place);
		found.extend(before.iter().map(Step::Input));
		found.push(Step::Argument(argument));
	}
	let rest = link.input_list.get(next..).unwrap_or(&[]);
	found.into_iter().chain(rest.iter().map(Step::Input))
}

fn push_input(encoder: &mut KeyEncoder, link: &Link, input: &LinkInput) -> Result<(), Undecided> {
	match input {
		LinkInput::Archive(path) => {
			encoder.push_text("archive");
			encoder.push_byte_list(stable_name(path));
		}
		LinkInput::NameFile(path) | LinkInput::Shared(path) => {
			encoder.push_text("content");
			encoder.push_byte_list(file_name(path));
			let content = link
				.content_map
				.get(path)
				.ok_or_else(|| Undecided::UnknownFile(path.display().to_string()))?;
			encoder.push_key(content);
		}
		LinkInput::Object(_) => encoder.push_text("object"),
		LinkInput::Toolchain(path) => {
			encoder.push_text("toolchain");
			encoder.push_byte_list(file_name(path));
		}
	}
	Ok(())
}

fn run_of(input: &LinkInput) -> Option<Run> {
	match input {
		LinkInput::Archive(path) if is_crate(path) => Some(Run::Crate),
		LinkInput::Object(_) => Some(Run::Object),
		LinkInput::Archive(_)
		| LinkInput::NameFile(_)
		| LinkInput::Shared(_)
		| LinkInput::Toolchain(_) => None,
	}
}

fn stable_name(path: &Path) -> &[u8] {
	let name = file_name(path);
	name.iter()
		.rposition(|byte| *byte == HASH_MARK)
		.filter(|_| is_crate(path))
		.and_then(|end| name.get(..end))
		.unwrap_or(name)
}

fn step_list<'link>(link: &'link Link, run_list: &[Run]) -> Vec<Step<'link>> {
	let mut found = Vec::new();
	let mut open = None;
	for step in joined_step_list(link) {
		let run = match &step {
			Step::Argument(argument) if is_library_switch(argument.as_bytes()) => {
				found.push(step);
				continue;
			}
			Step::Input(input) => run_of(input).filter(|run| run_list.contains(run)),
			Step::Argument(_) | Step::Run(_) => None,
		};
		match run {
			None => found.push(step),
			Some(known) if open != run => found.push(Step::Run(known)),
			Some(_) => {}
		}
		open = run;
	}
	found
}
