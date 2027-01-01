use app::Exit;
use setting::schema;

use crate::failure::Failure;
use crate::screen::Screen;

pub(crate) fn schema_command(screen: &mut Screen<'_>) -> Result<Exit, Failure> {
	screen.text(&format!("{document:#}\n", document = schema()))?;
	Ok(Exit::Ok)
}
