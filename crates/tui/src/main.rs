use std::error::Error;

mod app;
mod ui;

use app::App;
use clear_core::config::Config;

fn main() -> Result<(), Box<dyn Error>> {
    // toml config not working
    let config = Config::new();
    println!("{:?}", config);
    let mut app = App::new(config)?;

    app.run()?;

    Ok(())
}
