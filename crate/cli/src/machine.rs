use std::fs::DirBuilder;
use std::io;
use std::os::unix::fs::DirBuilderExt as _;
use std::path::Path;

use app::Exit;
use tempfile::env::{override_temp_dir, temp_dir};
use tempfile::tempfile_in;
use tree::GitVersion;
use ui::prose;
use ui::resource::env_name;

use crate::failure::Failure;
use crate::process_host::ProcessHost;

const OWN_TEMPORARY: &str = "tmp";
const PRIVATE_MODE: u32 = 0o700;
pub(crate) const TEMPORARY_VARIABLE: &str = "TMPDIR";

fn opened(folder: &Path) -> io::Result<()> {
	DirBuilder::new()
		.recursive(true)
		.mode(PRIVATE_MODE)
		.create(folder)?;
	tempfile_in(folder).map(drop)
}

pub(crate) fn verify_git(host: &ProcessHost) -> Result<(), Failure> {
	GitVersion::refusal(host.capture, &host.caller.directory)
		.map_or(Ok(()), |error| Err(Failure::from(error)))
}

pub(crate) fn verify_run(host: &ProcessHost) -> Result<(), Failure> {
	verify_temporary(host)?;
	verify_git(host)
}

fn verify_temporary(host: &ProcessHost) -> Result<(), Failure> {
	let folder = temp_dir();
	let Err(error) = tempfile_in(&folder) else {
		return Ok(());
	};
	let own = host.cache_or_nowhere()?.root().join(OWN_TEMPORARY);
	if opened(&own).is_ok() && override_temp_dir(&own).is_ok() {
		return Ok(());
	}
	Err(Failure::new(
		Exit::CantCreate,
		format!(
			"cannot write in the temporary folder {folder}: {error}",
			folder = folder.display()
		),
	)
	.with_help(prose!(
		"set {} to a folder you can write",
		env_name(TEMPORARY_VARIABLE)
	)))
}
