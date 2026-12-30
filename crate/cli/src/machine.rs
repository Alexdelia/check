use std::env::temp_dir;
use std::path::Path;

use app::Exit;
use tempfile::tempfile_in;
use tree::GitVersion;
use ui::prose;
use ui::resource::env_name;

use crate::failure::Failure;
use crate::process_host::ProcessHost;

pub(crate) const TEMPORARY_VARIABLE: &str = "TMPDIR";

pub(crate) fn verify_git(host: &ProcessHost) -> Result<(), Failure> {
	GitVersion::refusal(host.capture, &host.caller.directory)
		.map_or(Ok(()), |error| Err(Failure::from(error)))
}

pub(crate) fn verify_run(host: &ProcessHost) -> Result<(), Failure> {
	verify_temporary(&host.temporary)?;
	verify_temporary(&temp_dir())?;
	verify_git(host)
}

fn verify_temporary(folder: &Path) -> Result<(), Failure> {
	tempfile_in(folder).map(drop).map_err(|error| {
		Failure::new(
			Exit::CantCreate,
			format!(
				"cannot write in the temporary folder {folder}: {error}",
				folder = folder.display()
			),
		)
		.with_help(prose!(
			"set {} to a folder you can write",
			env_name(TEMPORARY_VARIABLE)
		))
	})
}
