use serde::Deserialize;
use serde_json::{Value, json};
use shinetribe_commerce_sdk::{
    AuthorityOperator, CatalogOperator, Error as CommerceError, MarketItemAssignment,
    MarketItemScope, MarketOfferApproval, MarketOfferScope, MarketSellerEnrollment,
    MarketSellerRegistration, MarketSellerScope, OfferProposalScope, OfferProposalTerms,
    PendingOfferProposalQuery,
};
use std::{error::Error, fs, process::ExitCode};

const USAGE: &str =
    "usage: commerce-market-operator authority|catalog ORIGIN CA.pem IDENTITY.pem REQUEST.json";

#[derive(Deserialize)]
#[serde(
    tag = "operation",
    content = "request",
    rename_all = "kebab-case",
    deny_unknown_fields
)]
enum AuthorityAction {
    Enroll {
        store: u32,
        seller: u32,
        approval: String,
    },
    Enrollment {
        store: u32,
        seller: u32,
    },
    ByReview {
        store: u32,
        approval: String,
    },
}

#[derive(Deserialize)]
#[serde(
    tag = "operation",
    content = "request",
    rename_all = "kebab-case",
    deny_unknown_fields
)]
enum CatalogAction {
    Assign(MarketItemAssignment),
    Assignment(MarketItemScope),
    Proposal(OfferProposalScope),
    ProposalStatus(OfferProposalScope),
    PendingProposals(PendingOfferProposalQuery),
    Decline {
        store: u32,
        #[serde(flatten)]
        terms: OfferProposalTerms,
    },
    Register(MarketSellerRegistration),
    Registration(MarketSellerScope),
    Approve(MarketOfferApproval),
    Approval(MarketOfferScope),
}

async fn authority(
    client: AuthorityOperator,
    action: AuthorityAction,
) -> Result<Value, Box<dyn Error>> {
    match action {
        AuthorityAction::Enroll {
            store,
            seller,
            approval,
        } => {
            let result = client
                .enroll_market_seller(&MarketSellerEnrollment {
                    store,
                    seller,
                    approval: &approval,
                })
                .await;
            if let Err(error) = result {
                let uncertain = match &error {
                    CommerceError::Transport(_) | CommerceError::InvalidResponse => true,
                    CommerceError::Service { status, .. } => status.is_server_error(),
                    _ => false,
                };
                if !uncertain
                    || !matches!(
                        client.market_seller_by_review(store, &approval).await,
                        Ok(Some(enrolled)) if enrolled == seller
                    )
                {
                    return Err(error.into());
                }
            }
        }
        AuthorityAction::Enrollment { store, seller } => {
            return Ok(serde_json::to_value(
                client.market_seller_enrollment(store, seller).await?,
            )?);
        }
        AuthorityAction::ByReview { store, approval } => {
            return Ok(client
                .market_seller_by_review(store, &approval)
                .await?
                .map_or(Value::Null, |seller| json!({ "seller": seller })));
        }
    }
    Ok(json!({ "accepted": true }))
}

async fn catalog(client: CatalogOperator, action: CatalogAction) -> Result<Value, Box<dyn Error>> {
    match action {
        CatalogAction::Assign(request) => client.assign_market_item(&request).await?,
        CatalogAction::Register(request) => client.set_market_seller(&request).await?,
        CatalogAction::Approve(request) => client.approve_market_offer(&request).await?,
        CatalogAction::Decline { store, terms } => {
            client.decline_market_offer_proposal(store, &terms).await?;
        }
        CatalogAction::Assignment(scope) => {
            return Ok(serde_json::to_value(
                client.market_item_assignment_status(scope).await?,
            )?);
        }
        CatalogAction::Proposal(scope) => {
            return Ok(serde_json::to_value(client.offer_proposal(scope).await?)?);
        }
        CatalogAction::ProposalStatus(scope) => {
            return Ok(serde_json::to_value(
                client.offer_proposal_status(scope).await?,
            )?);
        }
        CatalogAction::PendingProposals(query) => {
            return Ok(serde_json::to_value(
                client.pending_offer_proposals(query).await?,
            )?);
        }
        CatalogAction::Registration(scope) => {
            return Ok(serde_json::to_value(
                client.market_seller_status(scope).await?,
            )?);
        }
        CatalogAction::Approval(scope) => {
            return Ok(serde_json::to_value(
                client.market_offer_status(scope).await?,
            )?);
        }
    }
    Ok(json!({ "accepted": true }))
}

async fn run(args: &[String]) -> Result<Value, Box<dyn Error>> {
    let [role, origin, ca, identity, request] = args else {
        return Err(USAGE.into());
    };
    match role.as_str() {
        "authority" => {
            let action = serde_json::from_slice(&fs::read(request)?)?;
            let client = AuthorityOperator::new(origin, &fs::read(ca)?, &fs::read(identity)?)?;
            authority(client, action).await
        }
        "catalog" => {
            let action = serde_json::from_slice(&fs::read(request)?)?;
            let client = CatalogOperator::new(origin, &fs::read(ca)?, &fs::read(identity)?)?;
            catalog(client, action).await
        }
        _ => Err(USAGE.into()),
    }
}

fn main() -> ExitCode {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let result = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|error| -> Box<dyn Error> { error.into() })
        .and_then(|runtime| runtime.block_on(run(&args)));
    match result {
        Ok(receipt) => {
            println!("{receipt}");
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("Market operator: {error}");
            ExitCode::FAILURE
        }
    }
}
