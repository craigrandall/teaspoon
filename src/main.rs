//! `tsp`: privacy-safe inventory and Markdown export of Outlook `.pst` and `.msg` files (the teaspoon miner).

mod archive;
mod bakeoff;
mod body;
mod cli;
mod codepage;
mod content_hash;
mod dry_run;
mod envelope_props;
mod export;
mod export_source;
mod layout;
mod model;
mod msg_report;
mod naming;
mod oxmsg_classify;
mod oxmsg_decode;
mod oxmsg_envelope;
mod oxmsg_extract;
mod oxmsg_structure;
mod plan;
mod pst;
mod pst_attachments;
mod pst_envelope;
mod pst_export;
mod pst_names;
mod pst_password;
mod pst_text;
#[cfg(test)]
mod robustness_tests;
mod rtf_deencap;
mod shared;
mod source_msg;
mod source_pst;
mod stage;
#[cfg(test)]
mod tests;
mod verify;
mod verify_archive;
mod verify_attachments;
mod verify_bodies;
mod verify_deencap;
mod verify_envelope;
mod vocab;

use std::io::IsTerminal;

use anyhow::Result;
use clap::Parser;

use crate::bakeoff::run_bakeoff;
use crate::cli::{Args, InputKind, classify_input_with};
use crate::dry_run::run_dry_run;
use crate::export::{ExportOptions, ExportStatus, prompt_for_consent, run_export};
use crate::oxmsg_extract::run_msg_extract;
use crate::pst::run_pst_diagnostic;
use crate::pst_attachments::AnsiPstRefusal;
use crate::pst_password::PasswordRefusal;
use crate::verify::run_msg_verify;
use crate::verify_archive::run_archive_verify;
use crate::verify_attachments::run_attachments_verify;
use crate::verify_bodies::run_bodies_verify;
use crate::verify_deencap::run_deencap_verify;
use crate::verify_envelope::run_envelope_verify;

/// Exit status of a run that failed: something broke (a file would not open, the input was not
/// usable, a store property had an unexpected type).
const EXIT_ERROR: i32 = 1;

/// Exit status of a run that understood the input and declined to proceed, so that it read or
/// wrote nothing the caller asked for, and the caller can fix the cause: an export that needs
/// consent, a password-protected PST whose password is missing or wrong, and an ANSI-format PST
/// (only Unicode PSTs are exported).
const EXIT_REFUSED: i32 = 2;

/// Exit status of an export that wrote its archive but could not read a message or an
/// attachment (each is recorded as failed in the archive and counted in the report), when
/// `--fail-on-loss` was given. Without that flag such an export exits 0.
const EXIT_LOSS: i32 = 3;

/// Exit status of `--verify-archive` when it found at least one violation (decision 26). 0 means
/// a clean archive, and [`EXIT_ERROR`] means the verifier could not run (the input is not an
/// archive).
const EXIT_VERIFY_FAILED: i32 = 4;

/// Added to an error whose chain holds an unexpected end of file, so a truncated input says so
/// instead of ending with a bare I/O message. Content-free: it names no file.
const TRUNCATED_INPUT: &str =
    "the input file ends before the structure it declares; it may be truncated";

fn main() {
    if let Err(err) = run() {
        let err = explain_truncation(err);
        // The text the default `fn main() -> Result<()>` printed, so standard error is unchanged
        // apart from the line `explain_truncation` may add.
        eprintln!("Error: {err:?}");
        std::process::exit(exit_code(&err));
    }
}

/// True when any error in the chain is an I/O error of kind unexpected end of file.
fn ends_early(err: &anyhow::Error) -> bool {
    err.chain().any(|cause| {
        cause
            .downcast_ref::<std::io::Error>()
            .is_some_and(|io| io.kind() == std::io::ErrorKind::UnexpectedEof)
    })
}

/// Puts [`TRUNCATED_INPUT`] on top of an error caused by an unexpected end of file; every other
/// error is returned unchanged. The original messages stay in the chain, and the exit status
/// does not depend on the added context.
fn explain_truncation(err: anyhow::Error) -> anyhow::Error {
    if ends_early(&err) {
        err.context(TRUNCATED_INPUT)
    } else {
        err
    }
}

/// The exit status of a failed run: [`EXIT_REFUSED`] for a password refusal or an ANSI PST
/// refusal (found whatever context was added to it), [`EXIT_ERROR`] for every other error.
fn exit_code(err: &anyhow::Error) -> i32 {
    if err.downcast_ref::<PasswordRefusal>().is_some()
        || err.downcast_ref::<AnsiPstRefusal>().is_some()
    {
        EXIT_REFUSED
    } else {
        EXIT_ERROR
    }
}

fn run() -> Result<()> {
    let args = Args::parse();

    if args.recursive
        && !(args.verify_envelope
            || args.verify_deencap
            || args.verify_bodies
            || args.verify_attachments)
    {
        anyhow::bail!(
            "--recursive applies only to --verify-envelope, --verify-deencap, --verify-bodies, and --verify-attachments"
        );
    }

    if args.bakeoff_md {
        // The input is a directory of recovered HTML, not a mail container.
        return run_bakeoff(&args.input, args.bakeoff_dump.as_deref());
    }

    if args.verify_archive {
        // The input is an archive directory, not a mail container.
        return match run_archive_verify(&args.input)? {
            true => Ok(()),
            false => std::process::exit(EXIT_VERIFY_FAILED),
        };
    }

    if let Some(out) = &args.out {
        if args.dry_run {
            return run_dry_run(&args.input, out);
        }
        let options = ExportOptions {
            overwrite: args.overwrite,
            source_hash: !args.no_source_hash,
            interactive: std::io::stdin().is_terminal(),
            fail_on_loss: args.fail_on_loss,
        };
        return match run_export(&args.input, out, &options, &mut prompt_for_consent)? {
            ExportStatus::Completed => Ok(()),
            // Nothing was written; the reason was printed. Exit status 2 is "refused", as
            // distinct from 1 (an error).
            ExportStatus::Refused => std::process::exit(EXIT_REFUSED),
            // The archive is written and the warnings were printed; the exit status tells the
            // caller that something in it is recorded as failed.
            ExportStatus::CompletedWithLoss => std::process::exit(EXIT_LOSS),
        };
    }

    match classify_input_with(&args.input, args.recursive)? {
        InputKind::Pst => {
            if args.verify_bodies {
                anyhow::bail!("--verify-bodies applies only to .msg input");
            }
            if args.verify_attachments {
                anyhow::bail!("--verify-attachments applies only to .msg input");
            }
            run_pst_diagnostic(&args.input)
        }
        InputKind::Msg {
            files,
            subdirectories_skipped,
        } => {
            // (With --recursive, `classify_input_with` has already scanned the directory down to
            // the depth cap and counted the directories below it in `subdirectories_skipped`.)
            // The custom MS-OXMSG extraction path is the .msg path (M3f).
            // `msg_parser` survives only as the independent oracle behind
            // --verify (ADR: custom MS-OXMSG parser graduates to the
            // production MSG path). The transitional --oxmsg and --extract
            // flags were retired in M3g.
            if args.verify {
                run_msg_verify(&files, subdirectories_skipped)
            } else if args.verify_envelope {
                run_envelope_verify(&files, subdirectories_skipped)
            } else if args.verify_deencap {
                run_deencap_verify(&files, subdirectories_skipped, args.dump_deencap.as_deref())
            } else if args.verify_bodies {
                run_bodies_verify(&files, subdirectories_skipped, args.dump_bodies.as_deref())
            } else if args.verify_attachments {
                run_attachments_verify(&files, subdirectories_skipped)
            } else {
                run_msg_extract(&files, subdirectories_skipped)
            }
        }
    }
}

#[cfg(test)]
mod exit_status_tests {
    use anyhow::{Context, anyhow};

    use super::*;

    #[test]
    fn a_password_refusal_exits_2_bare_or_with_context() {
        for refusal in [
            PasswordRefusal::Missing,
            PasswordRefusal::Wrong,
            PasswordRefusal::UnsupportedEncoding,
        ] {
            let bare = anyhow::Error::new(refusal);
            assert_eq!(exit_code(&bare), EXIT_REFUSED, "{refusal:?}");
            let wrapped = Err::<(), anyhow::Error>(bare)
                .context("while opening the PST")
                .unwrap_err();
            assert_eq!(
                exit_code(&wrapped),
                EXIT_REFUSED,
                "{refusal:?} with context"
            );
        }
    }

    #[test]
    fn any_other_error_exits_1() {
        assert_eq!(exit_code(&anyhow!("failed to open PST")), EXIT_ERROR);
        assert_eq!(
            exit_code(&anyhow!(
                "PidTagPstPassword has an unexpected type; cannot verify the PST password"
            )),
            EXIT_ERROR
        );
        assert_eq!(
            exit_code(&anyhow!("TSP_PST_PASSWORD is not valid Unicode")),
            EXIT_ERROR
        );
    }

    #[test]
    fn the_statuses_are_distinct_and_not_success() {
        assert_ne!(EXIT_ERROR, EXIT_REFUSED);
        assert_ne!(EXIT_ERROR, 0);
        assert_ne!(EXIT_REFUSED, 0);
        assert_ne!(EXIT_LOSS, 0);
        assert_ne!(EXIT_LOSS, EXIT_ERROR);
        assert_ne!(EXIT_VERIFY_FAILED, 0);
        for other in [EXIT_ERROR, EXIT_REFUSED, EXIT_LOSS] {
            assert_ne!(EXIT_VERIFY_FAILED, other);
        }
        assert_ne!(EXIT_LOSS, EXIT_REFUSED);
        assert_eq!(EXIT_LOSS, 3);
    }

    fn eof() -> std::io::Error {
        std::io::Error::from(std::io::ErrorKind::UnexpectedEof)
    }

    #[test]
    fn an_unexpected_end_of_file_anywhere_in_the_chain_is_explained() {
        let bare = anyhow::Error::new(eof());
        assert!(ends_early(&bare));
        let wrapped = Err::<(), std::io::Error>(eof())
            .context("failed to read the PST store")
            .unwrap_err();
        let explained = explain_truncation(wrapped);
        let text = format!("{explained:?}");
        assert!(text.starts_with(TRUNCATED_INPUT), "{text}");
        assert!(text.contains("failed to read the PST store"), "{text}");
        assert_eq!(exit_code(&explained), EXIT_ERROR);
    }

    #[test]
    fn other_errors_are_not_reworded() {
        for err in [
            anyhow!("failed to open PST"),
            anyhow::Error::new(std::io::Error::from(std::io::ErrorKind::NotFound)),
            anyhow::Error::new(std::io::Error::from(std::io::ErrorKind::PermissionDenied)),
        ] {
            assert!(!ends_early(&err));
            let before = format!("{err:?}");
            assert_eq!(format!("{:?}", explain_truncation(err)), before);
        }
    }

    #[test]
    fn a_password_refusal_stays_exit_2_whatever_else_is_in_the_chain() {
        let refusal = anyhow::Error::new(PasswordRefusal::Missing);
        assert_eq!(exit_code(&explain_truncation(refusal)), EXIT_REFUSED);
    }

    #[test]
    fn an_ansi_pst_refusal_is_exit_2_bare_or_with_context() {
        let bare = anyhow::Error::new(AnsiPstRefusal);
        assert_eq!(exit_code(&bare), EXIT_REFUSED);
        let with_context = anyhow::Error::new(AnsiPstRefusal).context("failed to read the PST");
        assert_eq!(exit_code(&with_context), EXIT_REFUSED);
        assert_eq!(exit_code(&explain_truncation(with_context)), EXIT_REFUSED);
    }

    #[test]
    fn an_ansi_pst_refusal_names_no_file_and_never_says_there_is_no_fixture() {
        // Display, not Debug: with RUST_BACKTRACE set (as CI does), Debug appends a backtrace
        // whose frames name this very test and source paths.
        let text = format!("{:#}", anyhow::Error::new(AnsiPstRefusal));
        assert!(text.contains("ANSI-format PST"), "{text}");
        assert!(!text.contains("fixture"), "{text}");
        assert!(!text.contains('/') && !text.contains('\\'), "{text}");
    }
}
