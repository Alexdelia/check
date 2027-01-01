use capture::{Captured, StepEnd};
use proc::{BoundedRun, End, RunStop, SpawnErrorKind};
use ui::ChildExit;

pub(crate) fn end_text(run: &BoundedRun) -> String {
	match (run.stop, run.finished.end) {
		(Some(RunStop::OutputLimit), _) => "stopped, more than 64 MiB of output".to_owned(),
		(Some(RunStop::Stopped), _) => "stopped".to_owned(),
		(Some(RunStop::TimedOut), _) => "timed out".to_owned(),
		(None, End::Exited(Some(ChildExit::Code(code)))) => format!("exit code {code}"),
		(None, End::Exited(Some(ChildExit::Signal(signal)))) => format!("signal {signal}"),
		(None, End::Exited(None)) => "unknown end".to_owned(),
		(None, End::SpawnFailed(kind)) => format!("not started, {kind:?}"),
	}
}

const fn refusal_text(kind: SpawnErrorKind) -> &'static str {
	match kind {
		SpawnErrorKind::LauncherMissing | SpawnErrorKind::NotFound => {
			"the program of its first line is not found"
		}
		SpawnErrorKind::NotExecutable => "the system does not let it run",
		SpawnErrorKind::Other | SpawnErrorKind::Unrecorded => {
			"the system refused, the run log has its words"
		}
	}
}

pub(crate) fn step_end(run: &BoundedRun) -> StepEnd {
	let captured = |code| Captured {
		code,
		stderr: run.finished.stderr.clone(),
		stdout: run.finished.stdout.clone(),
	};
	match (run.stop, run.finished.end) {
		(Some(RunStop::Stopped), _) => StepEnd::Stopped,
		(Some(RunStop::TimedOut), _) => StepEnd::TimedOut(captured(None)),
		(None, End::Exited(Some(ChildExit::Code(code)))) => StepEnd::Ran(captured(Some(code))),
		(Some(RunStop::OutputLimit), _) | (None, End::Exited(_)) => StepEnd::Ran(captured(None)),
		(None, End::SpawnFailed(kind)) => StepEnd::NotStarted(refusal_text(kind).to_owned()),
	}
}
