use capture::Capture;
use hook::HookDirectory;
use workspace::Workspace;

use crate::hook_difference::HOOK_FOLDER;

pub(crate) fn lost_hook_warning(capture: &dyn Capture, workspace: &Workspace) -> Option<String> {
	let folder = workspace.git.as_ref()?.common_dir().join(HOOK_FOLDER);
	let lost = HookDirectory::lost(capture, &workspace.root, &folder).ok()??;
	Some(match lost.help {
		Some(help) => format!("{message}: {help}", message = lost.message),
		None => lost.message,
	})
}
