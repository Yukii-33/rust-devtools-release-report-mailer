use std::{env, fmt, fs};

use devtools_release_report_mailer::{
    infrai_mailer::{DispatchError, ReportMailer},
    release_report::BuildEvent,
};

#[derive(Debug)]
enum CliError {
    Arguments,
    Read(std::io::Error),
    Event(serde_json::Error),
    Dispatch(DispatchError),
    Setup(devtools_release_report_mailer::infrai_mailer::MailError),
}

impl fmt::Display for CliError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Arguments => write!(f, "usage: release-report <event.json> <recipient>"),
            Self::Read(error) => write!(f, "cannot read event: {error}"),
            Self::Event(error) => write!(f, "invalid build event: {error}"),
            Self::Dispatch(error) => error.fmt(f),
            Self::Setup(error) => error.fmt(f),
        }
    }
}

#[tokio::main]
async fn main() {
    if let Err(error) = run().await {
        eprintln!("{error}");
        std::process::exit(1);
    }
}

async fn run() -> Result<(), CliError> {
    let mut args = env::args().skip(1);
    let path = args.next().ok_or(CliError::Arguments)?;
    let recipient = args.next().ok_or(CliError::Arguments)?;
    if args.next().is_some() {
        return Err(CliError::Arguments);
    }
    let raw = fs::read_to_string(path).map_err(CliError::Read)?;
    let event: BuildEvent = serde_json::from_str(&raw).map_err(CliError::Event)?;
    let mailer = ReportMailer::from_env().map_err(CliError::Setup)?;
    let receipt = mailer
        .dispatch(&event, &recipient)
        .await
        .map_err(CliError::Dispatch)?;
    println!(
        "{}",
        serde_json::to_string(&receipt).map_err(CliError::Event)?
    );
    Ok(())
}
