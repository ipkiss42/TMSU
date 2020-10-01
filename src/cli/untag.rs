use std::path::PathBuf;
use std::str::FromStr;

use lazy_static::lazy_static;
use structopt::StructOpt;

use crate::api::{self, untag::Warning};
use crate::cli::{locate_db, GlobalOptions, TagAndValueNames};
use crate::errors::*;

lazy_static! {
    static ref EXAMPLES: String = super::generate_examples(&[
        ("tmsu untag mountain.jpg hill country=germany", None),
        ("tmsu untag --all mountain-copy.jpg", None),
        (
            "tmsu untag --tags=\"river underwater year=2017\" forest.jpg desert.jpg",
            None
        ),
    ]);
}

/// Disassociates FILE with the TAGs specified.
#[derive(Debug, StructOpt)]
#[structopt(after_help(EXAMPLES.as_str()))]
pub struct UntagOptions {
    /// Recursively remove tags from directory contents
    #[structopt(short, long)]
    recursive: bool,

    /// Do not follow symlinks (untag the link itself)
    #[structopt(short("P"), long)]
    no_dereference: bool,

    /// Strip each file of all tags
    #[structopt(short, long)]
    all: bool,

    /// The set of tags to remove
    #[structopt(short, long, conflicts_with("all"))]
    tags: Option<String>,

    /// The set of files (if using --all or --tags) or the set of tags to remove (otherwise)
    #[structopt(required(true))]
    args: Vec<String>,
}

impl UntagOptions {
    pub(super) fn execute(self, global_opts: &GlobalOptions) -> Result<()> {
        let db_path = locate_db(&global_opts.database)?;
        info!("Database path: {}", db_path.display());

        let recursive = !self.no_dereference;

        if self.all {
            let paths = parse_paths(&self.args);
            api::untag::untag_paths_all(&db_path, &paths, self.recursive, recursive)?;
        } else if let Some(tag_str) = self.tags {
            let paths = parse_paths(&self.args);
            let tokenized_tags = super::tokenize_tag_string(&tag_str);
            let cli_tags = parse_tags(&tokenized_tags)?;
            let tags_and_values = convert_tags(&cli_tags);

            let warnings = api::untag::untag_paths(
                &db_path,
                &paths,
                &tags_and_values,
                self.recursive,
                recursive,
            )?;

            print_warnings(&warnings);
        } else {
            if self.args.len() < 2 {
                return Err("tags to remove and files to untag must be specified".into());
            }
            let paths = parse_paths(&self.args[0..1]);
            let tags_and_values = convert_tags(&parse_tags(&self.args[1..])?);

            let warnings = api::untag::untag_paths(
                &db_path,
                &paths,
                &tags_and_values,
                self.recursive,
                recursive,
            )?;

            print_warnings(&warnings);
        }

        Ok(())
    }
}

fn parse_paths(strings: &[String]) -> Vec<PathBuf> {
    strings.iter().map(PathBuf::from).collect()
}

fn parse_tags(strings: &[String]) -> Result<Vec<TagAndValueNames>> {
    strings
        .iter()
        .map(|s| TagAndValueNames::from_str(s))
        .collect()
}

fn convert_tags(tags: &[TagAndValueNames]) -> Vec<api::TagAndOptionalValue> {
    tags.iter().map(|t| t.clone().into()).collect()
}

fn print_warnings(warnings: &[Warning]) {
    for warning in warnings {
        match warning {
            Warning::NotTagged(data) => eprintln!(
                "{}: file is not tagged '{}'",
                data.path.display(),
                serialize_tag(&data.tag_and_opt_value)
            ),
            Warning::ImplicitTagging(data) => eprintln!(
                "{}: cannot remove '{}': delete implication  to remove this tag",
                data.path.display(),
                serialize_tag(&data.tag_and_opt_value)
            ),
        }
    }
}

fn serialize_tag(tag_and_opt_value: &api::TagAndOptionalValue) -> String {
    match &tag_and_opt_value.value_name {
        None => tag_and_opt_value.tag_name.clone(),
        Some(val_name) => format!("{}={}", tag_and_opt_value.tag_name, val_name),
    }
}
