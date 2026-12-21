use shinetribe_commerce_sdk::{ApplicationFulfillmentStatus, AuthorityOperator, Scope};
use std::{error::Error, fs, process::ExitCode};

const USAGE: &str = "usage: commerce-application-fulfillment-status ORIGIN CA.pem IDENTITY.pem STORE PAYER REFERENCE";

async fn run(args: &[String]) -> Result<Option<ApplicationFulfillmentStatus>, Box<dyn Error>> {
    let [origin, ca, identity, store, payer, reference] = args else {
        return Err(USAGE.into());
    };
    let scope = Scope {
        store: store.parse()?,
        payer: payer.parse()?,
    };
    let client = AuthorityOperator::new(origin, &fs::read(ca)?, &fs::read(identity)?)?;
    Ok(client
        .application_fulfillment_status(scope, reference)
        .await?)
}

fn main() -> ExitCode {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let result = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|error| -> Box<dyn Error> { error.into() })
        .and_then(|runtime| runtime.block_on(run(&args)))
        .and_then(|status| Ok(serde_json::to_string(&status)?));
    match result {
        Ok(status) => {
            println!("{status}");
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("Application fulfillment status: {error}");
            ExitCode::FAILURE
        }
    }
}
