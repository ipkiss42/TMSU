mod info;
mod init;

use std::env;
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
            SubCommands::Info(info_opts) => info_opts.execute(&self.global_opts),
            SubCommands::Init(init_opts) => init_opts.execute(),
        }
    }
}

#[derive(Debug, StructOpt)]
enum SubCommands {
    Info(info::InfoOptions),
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

fn locate_db(db_path: &Option<PathBuf>) -> Result<PathBuf> {
    // Use the given path if available
    match db_path {
        Some(path) => Ok(path.clone()),
        // Fallback: look for the DB in parent directories
        None => match find_database_upwards()? {
            Some(path) => Ok(path),
            // Fallback: use the default database
            None => match get_user_default_db() {
                Some(path) => Ok(path),
                // OK, we finally give up...
                None => Err(ErrorKind::NoDatabaseFound(PathBuf::default()).into()),
            },
        },
    }
}

/// Look for .tmsu/db in the current directory and ancestors
fn find_database_upwards() -> Result<Option<PathBuf>> {
    let mut path = env::current_dir()?;

    loop {
        let mut db_path = path.clone();
        db_path.push(".tmsu");
        db_path.push("db");

        debug!("Looking for database at {:?}", &db_path);
        if db_path.is_file() {
            return Ok(Some(db_path));
        }

        match path.parent() {
            Some(parent) => {
                path = PathBuf::from(parent);
            }
            None => {
                return Ok(None);
            }
        }
    }
}

/// Return the path corresponding to $HOME/.tmsu/default.db,
/// or None if the home directory cannot be resolved
fn get_user_default_db() -> Option<PathBuf> {
    dirs::home_dir().map(|mut path| {
        path.push(".tmsu");
        path.push("default.db");
        path
    })
}

fn is_stdout_tty() -> bool {
    atty::is(atty::Stream::Stdout)
}

fn should_use_colour(color_mode: &ColorMode) -> bool {
    match color_mode {
        ColorMode::Always => true,
        ColorMode::Never => false,
        ColorMode::Auto => is_stdout_tty(),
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
