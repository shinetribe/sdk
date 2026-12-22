use serde::Deserialize;
use serde_json::{Value, json};
use shinetribe_commerce_sdk::{
    AuthorityOperator, BillingPayerBinding, BillingPayerBindingStatus, BillingPayerScope,
    CatalogOperator, Error as CommerceError, InventoryOperator, MarketItemAssignment,
    MarketItemAssignmentStatus, MarketItemScope, MarketOfferApproval, MarketOfferApprovalStatus,
    MarketOfferScope, MarketSellerEnrollment, MarketSellerPolicyMapping, MarketSellerRegistration,
    MarketSellerRegistrationStatus, MarketSellerScope, OfferProposalScope, OfferProposalState,
    OfferProposalTerms, OpeningStock, PendingOfferProposalQuery,
};
use std::{error::Error, fs, process::ExitCode};

const USAGE: &str = "usage: commerce-market-operator authority|catalog|inventory ORIGIN CA.pem IDENTITY.pem REQUEST.json";

#[derive(Deserialize)]
#[serde(
    tag = "operation",
    content = "request",
    rename_all = "kebab-case",
    deny_unknown_fields
)]
enum AuthorityAction {
    BindPayer(BillingPayerBinding),
    PayerBinding(BillingPayerScope),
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
    MapSeller(MarketSellerPolicyMapping),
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

#[derive(Deserialize)]
#[serde(
    tag = "operation",
    content = "request",
    rename_all = "kebab-case",
    deny_unknown_fields
)]
enum InventoryAction {
    OpenStock(OpeningStock),
}

async fn authority(
    client: AuthorityOperator,
    action: AuthorityAction,
) -> Result<Value, Box<dyn Error>> {
    match action {
        AuthorityAction::BindPayer(request) => {
            let scope = BillingPayerScope {
                subject: request.subject,
                installation: request.installation,
            };
            confirm_write(
                client.bind_billing_payer(&request).await,
                client.billing_payer_status(scope),
                BillingPayerBindingStatus {
                    revision: request.revision,
                    attachment_revision: request.attachment_revision,
                    payer: request.payer,
                    current_attachment_revision: Some(request.attachment_revision),
                    current_store: Some(request.store),
                },
            )
            .await?;
        }
        AuthorityAction::PayerBinding(scope) => {
            return Ok(serde_json::to_value(
                client.billing_payer_status(scope).await?,
            )?);
        }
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
            confirm_write(
                result,
                client.market_seller_by_review(store, &approval),
                seller,
            )
            .await?;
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
        AuthorityAction::MapSeller(mapping) => {
            confirm_replay(
                client.map_market_seller(&mapping).await,
                client.map_market_seller(&mapping),
            )
            .await?;
        }
    }
    Ok(json!({ "accepted": true }))
}

async fn confirm_write<T: PartialEq>(
    result: Result<(), CommerceError>,
    readback: impl Future<Output = Result<Option<T>, CommerceError>>,
    expected: T,
) -> Result<(), CommerceError> {
    let Err(error) = result else {
        return Ok(());
    };
    if uncertain_write(&error)
        && matches!(readback.await, Ok(Some(committed)) if committed == expected)
    {
        return Ok(());
    }
    Err(error)
}

fn uncertain_write(error: &CommerceError) -> bool {
    match error {
        CommerceError::Transport(_) | CommerceError::InvalidResponse => true,
        CommerceError::Service { status, .. } => {
            status.is_server_error() || matches!(status.as_u16(), 408 | 429)
        }
        _ => false,
    }
}

async fn inventory(
    client: InventoryOperator,
    action: InventoryAction,
) -> Result<Value, CommerceError> {
    let InventoryAction::OpenStock(stock) = action;
    confirm_replay(
        client.provision_opening_stock(stock).await,
        client.provision_opening_stock(stock),
    )
    .await?;
    Ok(json!({ "accepted": true }))
}

async fn confirm_replay(
    result: Result<(), CommerceError>,
    retry: impl Future<Output = Result<(), CommerceError>>,
) -> Result<(), CommerceError> {
    let Err(error) = result else {
        return Ok(());
    };
    if uncertain_write(&error) && retry.await.is_ok() {
        return Ok(());
    }
    Err(error)
}

async fn catalog(client: CatalogOperator, action: CatalogAction) -> Result<Value, Box<dyn Error>> {
    match action {
        CatalogAction::Assign(request) => {
            confirm_write(
                client.assign_market_item(&request).await,
                client.market_item_assignment_status(MarketItemScope {
                    store: request.store,
                    item: request.item,
                }),
                MarketItemAssignmentStatus {
                    seller: request.seller,
                },
            )
            .await?;
        }
        CatalogAction::Register(request) => {
            confirm_write(
                client.set_market_seller(&request).await,
                client.market_seller_status(request.scope),
                MarketSellerRegistrationStatus {
                    version: request.version,
                    attachment_revision: request.attachment_revision,
                    enabled: request.enabled,
                    current_attachment_revision: Some(request.attachment_revision),
                },
            )
            .await?;
        }
        CatalogAction::Approve(request) => {
            confirm_write(
                client.approve_market_offer(&request).await,
                client.market_offer_status(request.scope),
                MarketOfferApprovalStatus {
                    version: request.version,
                    attachment_revision: request.attachment_revision,
                    seller_version: request.seller_version,
                    offer_revision: request.revision,
                    seller: request.seller,
                    unit_price_minor: request.unit_price_minor,
                    return_window_seconds: request.return_window_seconds,
                    visible: true,
                    current_attachment_revision: Some(request.attachment_revision),
                },
            )
            .await?;
        }
        CatalogAction::Decline { store, terms } => {
            let scope = OfferProposalScope {
                store,
                item: terms.item,
                revision: terms.revision,
            };
            confirm_write(
                client.decline_market_offer_proposal(store, &terms).await,
                async {
                    let status = client.offer_proposal_status(scope).await?;
                    if !status.is_some_and(|status| status.state == OfferProposalState::Declined) {
                        return Ok(None);
                    }
                    Ok(client
                        .offer_proposal(scope)
                        .await?
                        .filter(|proposal| proposal.confirmation_limit_seconds.is_none())
                        .map(|proposal| proposal.terms))
                },
                terms,
            )
            .await?;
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
        "inventory" => {
            let action = serde_json::from_slice(&fs::read(request)?)?;
            let client = InventoryOperator::new(origin, &fs::read(ca)?, &fs::read(identity)?)?;
            Ok(inventory(client, action).await?)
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
