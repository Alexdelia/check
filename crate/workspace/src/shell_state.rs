use shell::{ShellEnv, ShellError};

use crate::AbsentShell;

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ShellState {
	Absent(AbsentShell),
	Failed(ShellError),
	None,
	Ready(ShellEnv),
}
