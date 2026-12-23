use shell::{ShellEnv, ShellError};

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ShellState {
	Failed(ShellError),
	None,
	Ready(ShellEnv),
}
