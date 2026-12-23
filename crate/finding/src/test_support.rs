mod parse;
pub(crate) mod sample;
mod view;

pub(crate) use parse::{parse_both, parse_stderr, parse_stdout};
pub(crate) use view::view;
