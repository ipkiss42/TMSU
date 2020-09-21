#[macro_use]
extern crate log;

use std::io::Write;

use env_logger::{Builder, Env};
use log::{LevelFilter, Log};

use crate::cli::TmsuOptions;

// Test utilities are public but only compiled when building/running tests
#[cfg(test)]
#[macro_use]
pub(crate) mod test_utils;

mod api;
mod cli;
mod entities;
mod errors;
mod fingerprint;
mod path;
mod query;
mod storage;
mod tree;

fn main() {
    let opts = TmsuOptions::parse();

    initialize_logging(opts.verbose_level());

    // Parse CLI args and dispatch to the right subcommand
    let result = opts.run();

    // If there is an error, print it and exit with a non-zero error code
    cli::print_error(result);
}

fn initialize_logging(extra_verbosity_level: u8) {
    // Print at warning level by default
    let filter = match extra_verbosity_level {
        0 => "tmsu=warn",
        1 => "tmsu=info",
        2 => "tmsu=debug",
        _ => "tmsu=trace",
    };

    // Warning messages are formatted using a minimalistic formatter, to allow outputting them on
    // the console via the warn! macro.
    // FIXME: this is a temporary hack, until warnings are handled in a better way
    let warn_logger = create_builder(filter)
        .format(|buf, record| {
            let warn_style = buf.default_level_style(record.level());
            writeln!(buf, "{}: {}", warn_style.value("tmsu"), record.args())
        })
        .build();
    let default_logger = create_builder(filter).build();

    // Initialize the global logger
    create_builder(filter)
        .format(move |_buf, record| {
            if record.level() == LevelFilter::Warn {
                warn_logger.log(record);
            } else {
                default_logger.log(record);
            }
            Ok(())
        })
        .init();
}

fn create_builder(filter: &str) -> Builder {
    let env = Env::new().filter_or("RUST_LOG", filter);
    env_logger::from_env(env)
}
