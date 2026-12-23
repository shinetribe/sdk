//! Authenticated Commerce Merchant, Authority, Catalog, and Inventory clients.

use reqwest::{StatusCode, Url, redirect::Policy};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use std::{fmt, time::Duration};

mod application_purchase;
mod authority_operator;
mod catalog_operator;
mod database_usage;
mod inference;
mod inventory_operator;
mod market;
mod private_operator;
mod subscription;
pub use application_purchase::{
    ApplicationPurchase, ApplicationPurchaseOutcome, ApplicationPurchaseRecoveryEvidence,
    ApplicationPurchaseRecoveryReceipt, ApplicationPurchaseRecoveryReviewer, ApplicationPurchaseReview,
    ApplicationPurchaseState, ApplicationPurchaseTerms,
};
pub use authority_operator::{
    ApplicationFulfillmentState, ApplicationFulfillmentStatus, AuthorityOperator,
    BillingPayerBinding, BillingPayerBindingStatus, BillingPayerScope, MarketSellerEnrollment,
    MarketSellerEnrollmentStatus, MarketSellerPolicyMapping,
};
pub use catalog_operator::{
    CatalogOperator, MarketItemAssignment, MarketItemAssignmentStatus, MarketItemScope,
    MarketOfferApproval, MarketOfferApprovalStatus, MarketOfferScope, MarketSellerRegistration,
    MarketSellerRegistrationStatus, MarketSellerScope, OfferProposalAuthor, OfferProposalReview,
    OfferProposalScope, OfferProposalState, OfferProposalStatus, OfferProposalTerms,
    PendingOfferProposalPage, PendingOfferProposalQuery,
};
pub use database_usage::{
    DatabaseOverageMandate, DatabaseOverageReview, DatabaseOverageScope, DatabaseUsageObservation,
    DatabaseUsagePreview,
};
pub use inference::{
    InferenceAdmission, InferenceEnvelope, InferenceFinish, InferenceHold, InferenceInvoice,
    InferencePhase, InferenceReservation, InferenceRoute, InferenceState, InferenceUsage,
};
pub use inventory_operator::{InventoryOperator, OpeningStock};
pub use market::{
    MarketCheckout, MarketCheckoutLine, MarketListing, MarketListings, MarketOrder, MarketOrders,
    MarketReceipt, MarketReceiptLine, MarketSession,
};
pub use subscription::{
    ApplicationPlanChange, ApplicationPlanChangeQuote, ApplicationPlanSelection,
    ApplicationReenrollment, ApplicationReenrollmentQuote, ApplicationRenewalEvent,
    ApplicationSubscription, ApplicationSubscriptionAccess, ApplicationSubscriptionReview,
    PlanCadence, SubscriptionEnrollment, SubscriptionPeriod, SubscriptionPlan,
    SubscriptionPlanChange, SubscriptionRenewal, SubscriptionRenewalEventKind,
    SubscriptionRenewalTarget, SubscriptionSelection, SubscriptionStatus,
};

const MAX_RESPONSE_BYTES: usize = 4096;

/// The store and payer selected by the caller's authorized Commerce session.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct Scope {
    pub store: u32,
    pub payer: u32,
}

/// The buyer's accepted offer revision and stable checkout reference.
#[derive(Debug, Serialize)]
pub struct Checkout<'a> {
    #[serde(flatten)]
    pub scope: Scope,
    pub reference: &'a str,
    pub item: u8,
    pub revision: u32,
    pub quantity: u8,
}

#[derive(Debug, Serialize)]
struct ReceiptLookup<'a> {
    #[serde(flatten)]
    scope: Scope,
    reference: &'a str,
}

/// Checkout balance in the selected book's minor units.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Balance {
    pub available_minor: u64,
}

/// The current Commerce payer binding for an authenticated Merchant session.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct BillingSession {
    pub actor: u32,
    pub installation: u32,
    pub attachment_revision: u32,
    pub payer: u32,
    pub payer_binding_revision: Option<u32>,
}

#[derive(Serialize)]
struct StoreLookup {
    store: u32,
}

/// The settled amount, correlated to the request's stable reference.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Receipt {
    pub amount_minor: u64,
}

#[derive(Debug)]
pub enum Error {
    InvalidOrigin,
    InvalidTlsRoot,
    Transport(reqwest::Error),
    InvalidResponse,
    UsagePreviewUnbound,
    Service {
        status: StatusCode,
        rejection_code: Option<u8>,
    },
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidOrigin => f.write_str("Commerce requires an HTTPS origin"),
            Self::InvalidTlsRoot => f.write_str("Commerce TLS root must contain PEM certificates"),
            Self::Transport(_) => f.write_str("Commerce transport failed"),
            Self::InvalidResponse => f.write_str("invalid Commerce response"),
            Self::UsagePreviewUnbound => {
                f.write_str("Commerce usage preview did not include its observation")
            }
            Self::Service {
                status,
                rejection_code: Some(code),
            } => write!(
                f,
                "Commerce returned HTTP {status} with rejection code {code}"
            ),
            Self::Service { status, .. } => write!(f, "Commerce returned HTTP {status}"),
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Transport(error) => Some(error),
            _ => None,
        }
    }
}

#[derive(Deserialize)]
struct ServiceError {
    error: String,
    code: Option<u8>,
}

/// A consumer supplies a Merchant session per request. The client never retries
/// a checkout on the caller's behalf.
#[derive(Clone)]
pub struct Client {
    origin: Url,
    http: reqwest::Client,
}

impl Client {
    pub fn new(origin: &str) -> Result<Self, Error> {
        Self::with_tls_root(origin, None)
    }

    /// Add a private trust root while retaining certificate and host checks.
    pub fn with_tls_root(origin: &str, root_pem: Option<&[u8]>) -> Result<Self, Error> {
        let origin = https_origin(origin)?;
        let mut http = http_builder();
        if let Some(pem) = root_pem {
            http = add_tls_roots(http, pem)?;
        }
        let http = http.build().map_err(Error::Transport)?;
        Ok(Self { origin, http })
    }

    pub async fn billing_session(
        &self,
        session: &str,
        store: u32,
    ) -> Result<BillingSession, Error> {
        self.send("v1/billing/session", session, &StoreLookup { store })
            .await?
            .required()
    }

    pub async fn balance(&self, session: &str, scope: Scope) -> Result<Balance, Error> {
        self.send("v1/billing/balance", session, &scope)
            .await?
            .required()
    }

    /// Require support for payer-bound Home purchase and recurring consent.
    pub async fn check_home_consent_contract(&self) -> Result<(), Error> {
        #[derive(Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct Contract {
            revision: u32,
            payer_binding_fence: bool,
        }
        let endpoint = self
            .origin
            .join("v1/billing/consent-contract")
            .map_err(|_| Error::InvalidOrigin)?;
        let contract: Contract = send_request(self.http.get(endpoint)).await?.required()?;
        if contract.revision == 1 && contract.payer_binding_fence {
            Ok(())
        } else {
            Err(Error::InvalidResponse)
        }
    }

    /// Following an uncertain result, look up the original reference or replay
    /// the original checkout request with that same reference and accepted terms.
    pub async fn checkout(&self, session: &str, request: &Checkout<'_>) -> Result<Receipt, Error> {
        self.send("v1/checkout", session, request).await?.required()
    }

    /// `None` means Commerce explicitly reported a missing receipt.
    pub async fn receipt(
        &self,
        session: &str,
        scope: Scope,
        reference: &str,
    ) -> Result<Option<Receipt>, Error> {
        self.send("v1/receipt", session, &ReceiptLookup { scope, reference })
            .await?
            .decode(true)
    }

    async fn send(
        &self,
        path: &str,
        session: &str,
        body: &impl Serialize,
    ) -> Result<Response, Error> {
        let endpoint = self.origin.join(path).map_err(|_| Error::InvalidOrigin)?;
        send_request(self.http.post(endpoint).bearer_auth(session).json(body)).await
    }
}

fn https_origin(origin: &str) -> Result<Url, Error> {
    let origin = Url::parse(origin).map_err(|_| Error::InvalidOrigin)?;
    if origin.scheme() != "https"
        || origin.host().is_none()
        || !origin.username().is_empty()
        || origin.password().is_some()
        || origin.path() != "/"
        || origin.query().is_some()
        || origin.fragment().is_some()
    {
        return Err(Error::InvalidOrigin);
    }
    Ok(origin)
}

fn http_builder() -> reqwest::ClientBuilder {
    reqwest::Client::builder()
        .https_only(true)
        .redirect(Policy::none())
        .retry(reqwest::retry::never())
        .timeout(Duration::from_secs(10))
}

fn add_tls_roots(
    mut http: reqwest::ClientBuilder,
    pem: &[u8],
) -> Result<reqwest::ClientBuilder, Error> {
    let roots = reqwest::Certificate::from_pem_bundle(pem).map_err(|_| Error::InvalidTlsRoot)?;
    if roots.is_empty() {
        return Err(Error::InvalidTlsRoot);
    }
    for root in roots {
        http = http.add_root_certificate(root);
    }
    Ok(http)
}

async fn send_request(request: reqwest::RequestBuilder) -> Result<Response, Error> {
    let response = request.send().await.map_err(Error::Transport)?;
    let status = response.status();
    let body = match read_response_body(response).await {
        Ok(body) => body,
        Err(error) if status.is_success() => return Err(error),
        // The status is usable, but partial bytes cannot prove a typed problem.
        Err(_) => Vec::new(),
    };
    Ok(Response { status, body })
}

async fn read_response_body(mut response: reqwest::Response) -> Result<Vec<u8>, Error> {
    let mut body = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(Error::Transport)? {
        if chunk.len() > MAX_RESPONSE_BYTES - body.len() {
            return Err(Error::InvalidResponse);
        }
        body.extend_from_slice(&chunk);
    }
    Ok(body)
}

struct Response {
    status: StatusCode,
    body: Vec<u8>,
}

impl Response {
    fn required<T: DeserializeOwned>(self) -> Result<T, Error> {
        self.decode(false)?.ok_or(Error::InvalidResponse)
    }

    fn decode<T: DeserializeOwned>(self, receipt_lookup: bool) -> Result<Option<T>, Error> {
        self.optional(receipt_lookup.then_some("receipt_missing"))
    }

    fn optional<T: DeserializeOwned>(
        self,
        missing_error: Option<&str>,
    ) -> Result<Option<T>, Error> {
        if self.status == StatusCode::OK {
            return serde_json::from_slice(&self.body)
                .map(Some)
                .map_err(|_| Error::InvalidResponse);
        }
        let problem = serde_json::from_slice::<ServiceError>(&self.body).ok();
        if self.status == StatusCode::NOT_FOUND
            && problem
                .as_ref()
                .is_some_and(|p| Some(p.error.as_str()) == missing_error)
        {
            return Ok(None);
        }
        let rejection_code = problem
            .filter(|p| self.status == StatusCode::CONFLICT && p.error == "rejected")
            .and_then(|p| p.code);
        Err(Error::Service {
            status: self.status,
            rejection_code,
        })
    }
}

#[cfg(test)]
mod tests;
