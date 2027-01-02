use capture::LocalFuture;

use crate::fix_pass::FixPass;
use crate::opened::Opened;
use crate::run_error::RunError;
use crate::toolchain_step::{RefusedMap, ToolchainStep};

pub(crate) fn toolchained<'call>(
	pass: &'call FixPass<'call>,
	opened: Opened,
) -> LocalFuture<'call, Result<Opened, RunError>> {
	Box::pin(async move {
		let run = pass.check_run(&opened);
		let (mut refused_map, has_installed) = ToolchainStep { run: &run }.install().await;
		run.finish().await;
		let fresh = if has_installed {
			pass.reopened(RefusedMap::new()).await?
		} else {
			opened
		};
		let fresh_run = pass.check_run(&fresh);
		refused_map.extend(ToolchainStep { run: &fresh_run }.lacking().await);
		fresh_run.finish().await;
		Ok(Opened {
			refused_map,
			..fresh
		})
	})
}
