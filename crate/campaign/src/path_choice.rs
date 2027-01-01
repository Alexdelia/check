use std::ffi::{OsStr, OsString};
use std::fs;
use std::os::unix::ffi::OsStringExt as _;
use std::path::{Path, PathBuf};

use crate::byte_text::ByteText;
use crate::change::{Change, Manner, ModeSet, write};
use crate::random::Random;
use crate::step::StepKind;
use crate::step_choice::{Chosen, StepChoice};
use crate::tree_state::FileState;
use crate::trouble::{Attempt, OnDisk as _};

const EXECUTABLE_PERCENT: u64 = 60;
const NOT_UTF_8: u8 = 0xff;

pub(crate) fn added(choice: &StepChoice<'_>, random: &mut Random) -> Attempt<Option<Chosen>> {
	let Some(path) = random.choice(&choice.source_list) else {
		return Ok(None);
	};
	let salt = random.below(1000);
	let stem = path.file_stem().unwrap_or_default();
	let name = match random.below(10) {
		0 => named(path, &OsString::from(format!("with space {salt}"))),
		1 => {
			let mut byte_list = format!("odd_{salt}_").into_bytes();
			byte_list.push(NOT_UTF_8);
			named(path, &OsString::from_vec(byte_list))
		}
		_ => {
			let mut copy = stem.to_owned();
			copy.push(format!("_copy{salt}"));
			named(path, &copy)
		}
	};
	let full = choice.full(path);
	let content = fs::read(&full).at("read", &full)?;
	let what = format!(
		"{name} from {path}",
		name = name.display(),
		path = path.display()
	);
	Ok(Some(Chosen::new(
		StepKind::Add,
		what,
		vec![write(&name, content, Manner::InPlace)],
	)))
}

pub(crate) fn mode_changed(
	choice: &StepChoice<'_>,
	random: &mut Random,
) -> Attempt<Option<Chosen>> {
	let path_list = if random.chance(EXECUTABLE_PERCENT) && !choice.executable_list.is_empty() {
		&choice.executable_list
	} else {
		&choice.source_list
	};
	let Some(path) = random.choice(path_list) else {
		return Ok(None);
	};
	let is_executable =
		!FileState::read(&choice.full(path))?.is_some_and(|state| state.is_executable());
	let what = format!(
		"{path} {word}",
		path = path.display(),
		word = if is_executable {
			"executable"
		} else {
			"not executable"
		}
	);
	Ok(Some(Chosen::new(
		StepKind::Mode,
		what,
		vec![Change::Mode(ModeSet {
			is_executable,
			path: ByteText::of_path(path),
		})],
	)))
}

pub(crate) fn moved(choice: &StepChoice<'_>, random: &mut Random) -> Option<Chosen> {
	let from = random.choice(&choice.source_list)?;
	let salt = random.below(1000);
	let to = if random.chance(50) {
		let mut stem = from.file_stem()?.to_owned();
		stem.push(format!("_moved{salt}"));
		named(from, &stem)
	} else {
		let folder = random.choice(&choice.source_list)?.parent()?;
		let near = folder.join(from.file_name()?);
		if choice.full(&near).symlink_metadata().is_ok() {
			from.parent()?
				.join(format!("moved{salt}"))
				.join(from.file_name()?)
		} else {
			near
		}
	};
	Some(Chosen::new(
		StepKind::Move,
		format!("{from} to {to}", from = from.display(), to = to.display()),
		vec![Change::Move {
			from: ByteText::of_path(from),
			to: ByteText::of_path(&to),
		}],
	))
}

pub(crate) fn removed(choice: &StepChoice<'_>, random: &mut Random) -> Option<Chosen> {
	let path = random.choice(&choice.source_list)?;
	Some(Chosen::new(
		StepKind::Remove,
		path.display().to_string(),
		vec![Change::Remove(ByteText::of_path(path))],
	))
}

pub(crate) fn touched(choice: &StepChoice<'_>, random: &mut Random) -> Option<Chosen> {
	let path = random.choice(&choice.source_list)?;
	Some(Chosen::new(
		StepKind::Touch,
		path.display().to_string(),
		vec![Change::Touch(ByteText::of_path(path))],
	))
}

fn named(path: &Path, stem: &OsStr) -> PathBuf {
	let mut name = stem.to_owned();
	if let Some(extension) = path.extension() {
		name.push(".");
		name.push(extension);
	}
	path.with_file_name(name)
}
