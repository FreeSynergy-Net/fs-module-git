//! The program: `fs-git-credential-helper get` (git runs it with the request on standard input). All logic is in the library; this file only
//! reads the bounded request and the ticket, asks the vault and writes the answer. No answer is exit code 1 with nothing written (no text that could
//! carry a secret).
//!
//! Pattern: Facade (the process around the pure `answer`).

use std::io::{Read, Write};
use std::process::ExitCode;

use fs_git_credential_helper::{
    Credential, MAX_REQUEST_BYTES, ORGANISATIONS_VARIABLE, Request, TICKET_VARIABLE, answer,
};

fn main() -> ExitCode {
    let Some(command) = std::env::args().nth(1) else {
        return ExitCode::from(1);
    };
    if command != "get" {
        // `store` and `erase` are asked after a login: nothing is stored or forgotten here
        return ExitCode::SUCCESS;
    }
    let mut request = String::new();
    if std::io::stdin()
        .take(MAX_REQUEST_BYTES)
        .read_to_string(&mut request)
        .is_err()
    {
        return ExitCode::from(1);
    }
    let ticket = std::env::var(TICKET_VARIABLE).ok();
    let organisations = std::env::var(ORGANISATIONS_VARIABLE).unwrap_or_default();
    match answer(
        &command,
        &request,
        &organisations,
        ticket.as_deref(),
        redeem,
    ) {
        Some(text) if std::io::stdout().write_all(text.as_bytes()).is_ok() => ExitCode::SUCCESS,
        _ => ExitCode::from(1),
    }
}

/// The ONE call to the vault door with the ticket and the checked request (`git-credential(ticket, protocol, host, path)`). The door client
/// is not linked into this program yet: until it is (card of the vault lease), nothing is redeemed and the program answers with exit 1.
fn redeem(_ticket: &str, _request: &Request) -> Option<Credential> {
    None
}
