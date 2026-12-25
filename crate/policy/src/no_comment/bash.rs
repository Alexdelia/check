mod expansion;
mod frame;
mod heredoc;
mod heredoc_body;
#[cfg(test)]
mod heredoc_body_test;
mod lexer;
mod nested;

pub(super) use lexer::comment_list;
