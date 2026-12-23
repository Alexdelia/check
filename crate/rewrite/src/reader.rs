use std::io;
use std::path::Path;
use std::sync::Arc;

pub type Reader = Arc<dyn Fn(&Path) -> io::Result<Option<Vec<u8>>> + Send + Sync>;
