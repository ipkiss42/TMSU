mod init;

use std::path::PathBuf;
use std::process;
use std::str;

use structopt::clap::arg_enum;
use structopt::clap::AppSettings::{ColoredHelp, UnifiedHelpMessage, VersionlessSubcommands};
use structopt::StructOpt;

use crate::errors::*;

#[derive(Debug, StructOpt)]
#[structopt(
    name = "TMSU",
    about = "A tool for tagging your files and accessing them through a virtual filesystem",
    global_setting(UnifiedHelpMessage),  // Merge options and flags in the usage output
    global_setting(VersionlessSubcommands),  // Remove -V and --version for subcommands
    global_setting(ColoredHelp),  // Use colors by default
)]
pub struct TmsuOptions {
    // Externalize global options to a separate struct for convenience
    #[structopt(flatten)]
    global_opts: GlobalOptions,

    #[structopt(subcommand)]
    cmd: SubCommands,
}

impl TmsuOptions {
    /// Parse input options
    pub fn parse() -> Self {
        TmsuOptions::from_args()
    }

    /// Return the level of extra verbosity requested by the user
    pub fn verbose_level(&self) -> u8 {
        self.global_opts.verbose
    }

    /// CLI entry point, dispatching to subcommands
    pub fn run(self) -> Result<()> {
        match self.cmd {
            SubCommands::Init(init_opts) => init_opts.execute(),
        }
    }
}

#[derive(Debug, StructOpt)]
enum SubCommands {
    Init(init::InitOptions),
}

#[derive(Debug, StructOpt)]
struct GlobalOptions {
    /// Use the specified database
    #[structopt(short = "-D", long, env = "TMSU_DB", parse(from_os_str))]
    database: Option<PathBuf>,

    /// Colorize the output (auto/always/never)
    #[structopt(long, default_value = "auto")]
    color: ColorMode,

    /// Use the specified database
    #[structopt(short, long, parse(from_occurrences))]
    verbose: u8,
}

arg_enum! {
    #[derive(Debug)]
    enum ColorMode {
        Auto,
        Always,
        Never,
    }
}

pub fn print_error(result: Result<()>) {
    if let Err(error) = result {
        eprintln!("tmsu: {}", error);

        if let Some(backtrace) = error.backtrace() {
            eprintln!("backtrace: {:?}", backtrace);
        }

        process::exit(1);
    }
}
