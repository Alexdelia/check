mod bench;
mod fake_tool;
mod setting_text;

pub(crate) use bench::Bench;
pub(crate) use fake_tool::{FakeTool, file_list_of, ran, ran_with_error};
pub(crate) use setting_text::{check_of, command_of};
