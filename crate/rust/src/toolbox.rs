use std::collections::BTreeMap;
use std::ffi::{OsStr, OsString};

use capture::{Call, Captured, LocalFuture, Step, StepEnd, StepRunner};

use crate::target_runner::{PROFILE_FOLDER_VARIABLE, TEST_BINARY_VARIABLE};
use crate::test_end::{Halted, TestEnd, broken, output_text};
use crate::{TestRequest, UnfinishedTest};

const FIXED_ENV_LIST: [(&str, &str); 2] = [("CARGO_TERM_COLOR", "never"), ("INSTA_UPDATE", "no")];
const INSTA_ROOT_VARIABLE: &str = "INSTA_WORKSPACE_ROOT";
const PRIVATE_VARIABLE_LIST: [&str; 2] = [PROFILE_FOLDER_VARIABLE, TEST_BINARY_VARIABLE];

pub(crate) type EnvMap = BTreeMap<OsString, OsString>;

pub(crate) struct Toolbox<'run> {
	pub base_env: EnvMap,
	pub request: &'run TestRequest<'run>,
	pub step: &'run dyn StepRunner,
}

pub(crate) struct ToolCall<'call> {
	pub argument_list: Vec<OsString>,
	pub env: &'call EnvMap,
	pub help: &'static str,
	pub label: &'call str,
	pub line: Option<&'call dyn Fn(&str)>,
	pub program: &'call OsStr,
}

impl<'run> Toolbox<'run> {
	fn call(&self, tool: &ToolCall<'_>) -> Call {
		let mut env_map = self.base_env.clone();
		env_map.extend(
			tool.env
				.iter()
				.map(|(name, value)| (name.clone(), value.clone())),
		);
		env_map.into_iter().fold(
			Call::new(tool.program, self.request.root)
				.argument_list(tool.argument_list.iter().cloned())
				.env_clear(),
			|call, (name, value)| call.env(name, value),
		)
	}

	pub(crate) fn new(request: &'run TestRequest<'run>, step: &'run dyn StepRunner) -> Self {
		let mut base_env: EnvMap = request.env_list.iter().cloned().collect();
		for name in PRIVATE_VARIABLE_LIST {
			drop(base_env.remove(OsStr::new(name)));
		}
		base_env.extend(
			FIXED_ENV_LIST
				.into_iter()
				.map(|(name, value)| (name.into(), value.into())),
		);
		drop(base_env.insert(
			INSTA_ROOT_VARIABLE.into(),
			request.root.as_os_str().to_owned(),
		));
		Self {
			base_env,
			request,
			step,
		}
	}

	pub(crate) fn run<'call>(
		&'call self,
		tool: ToolCall<'call>,
	) -> LocalFuture<'call, Halted<Captured>> {
		Box::pin(async move {
			let step = Step {
				call: self.call(&tool),
				label: tool.label,
				line: tool.line,
			};
			match self.step.run(step).await {
				StepEnd::NotStarted(reason) => Err(broken(
					format!(
						"cannot start {program}: {reason}{help}",
						help = tool.help,
						program = tool.program.display()
					),
					"",
				)),
				StepEnd::Ran(captured) => Ok(captured),
				StepEnd::Stopped => Err(Box::new(TestEnd::Stopped(UnfinishedTest::default()))),
				StepEnd::TimedOut(captured) => Err(Box::new(TestEnd::TimedOut(UnfinishedTest {
					text: output_text(&captured),
					..UnfinishedTest::default()
				}))),
			}
		})
	}
}
