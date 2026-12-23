use std::io;
use std::path::Path;

use capture::{Captured, LocalFuture, on_thread};
use finding::{Parsed, Parser, ToolOutput};

const INLINE_BYTE_LIMIT: usize = 64 * 1024;

pub(crate) fn read<'run>(
	parser: &'run Parser,
	captured: &'run Captured,
	root: &'run Path,
	folder: &'run Path,
) -> LocalFuture<'run, io::Result<Parsed>> {
	Box::pin(async move {
		let size = captured.stdout.len().saturating_add(captured.stderr.len());
		if size <= INLINE_BYTE_LIMIT {
			return Ok(parsed(parser, captured, root, folder));
		}
		let (own_parser, own_captured) = (parser.clone(), captured.clone());
		let (own_root, own_folder) = (root.to_path_buf(), folder.to_path_buf());
		on_thread(move || parsed(&own_parser, &own_captured, &own_root, &own_folder)).await
	})
}

fn parsed(parser: &Parser, captured: &Captured, root: &Path, folder: &Path) -> Parsed {
	parser
		.parse(ToolOutput {
			stderr: &captured.stderr,
			stdout: &captured.stdout,
		})
		.located(root, folder)
}
