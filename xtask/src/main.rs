//! Repository tasks: the review catalogue, README generation, the documentation site, package validation, fixture verification,
//! output and Office comparison, the specification attribute inventory and the verification of a change.
#[cfg(test)]
mod accessibility;
mod allowance;
mod arguments;
mod captures;
mod compare_measurements;
mod compare_outputs;
mod digest;
mod inventory;
mod json;
mod layout_fixtures;
/// The capture support of the library's tests, whose refresh path is tested
/// beside the capture checks of this crate.
#[cfg(test)]
#[allow(dead_code)]
#[path = "../../tests/support/native_capture.rs"]
mod native_capture;
mod office;
mod package;
mod parity;
mod readme;
mod review;
mod site;
#[cfg(test)]
mod testing;
mod validate;
mod verify;

use arguments::Arguments;
use std::{
    path::{Path, PathBuf},
    process::ExitCode,
};

const HELP: &str = "Usage: cargo xtask COMMAND [OPTIONS]

Commands:
  verify                 Run the formatting check, the lints and every test.
  review                 Render the review catalogue to target/review/.
  readme                 Regenerate the README examples and their previews.
  site [--check]         Generate the documentation site in docs/html/.
  validate PACKAGE...    Validate DOCX and PPTX parts against ECMA-376.
  inventory [--write]    Check or refresh the attribute inventory.
  verify-layout          Verify the frozen native layout captures.
  refresh-captures       Refresh captured packages whose canonical XML changed.
  compare-outputs        Compare the models and packages of two executables.
  compare-measurements   Verify measurement fixtures and compare candidates.
  office-compare         Compare native layout with recorded Word and PowerPoint lines.
  painter-parity         Compare the native PDF and PNG painters page by page.

Use cargo xtask COMMAND --help for the options of a command.
";

/// A command reports a failure that is not an error, such as a schema
/// violation or a comparison difference, through its exit code.
pub(crate) type Outcome = Result<ExitCode, String>;

pub(crate) fn repository() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("xtask lies inside the repository")
        .to_path_buf()
}

fn main() -> ExitCode {
    let mut arguments = Arguments::from_environment();
    let outcome = match arguments.next().as_deref() {
        Some("readme") => readme::run(arguments),
        Some("review") => review::run(arguments),
        Some("site") => site::run(arguments),
        Some("validate") => validate::run(arguments),
        Some("inventory") => inventory::run(arguments),
        Some("verify-layout") => layout_fixtures::run(arguments),
        Some("refresh-captures") => captures::run(arguments),
        Some("compare-outputs") => compare_outputs::run(arguments),
        Some("compare-measurements") => compare_measurements::run(arguments),
        Some("office-compare") => office::run(arguments),
        Some("painter-parity") => parity::run(arguments),
        Some("verify") => verify::run(arguments),
        None | Some("--help" | "-h" | "help") => {
            print!("{HELP}");
            Ok(ExitCode::SUCCESS)
        }
        Some(command) => Err(format!("unknown command: {command}; use --help")),
    };
    outcome.unwrap_or_else(|message| {
        eprintln!("{message}");
        ExitCode::FAILURE
    })
}
