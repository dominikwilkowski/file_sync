//! Renders the screen in each of its states to PNG files.
//!
//! cargo run --example screenshots --features preview -- <folder>

use std::{env, path::PathBuf};

use file_sync::ui::Preview;

fn main() {
	let folder =
		env::args().nth(1).map(PathBuf::from).expect("usage: screenshots <folder>");

	for file in Preview::render_all(&folder).expect("every scene renders") {
		println!("{}", file.display());
	}
}
