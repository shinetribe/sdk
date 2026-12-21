use crate::{Error, private_operator::PrivateOperator};
use serde::{Deserialize, Serialize};

const SELLERS: &str = "v1/catalog/market-sellers";
const SELLER_STATUS: &str = "v1/catalog/market-sellers/status";
const ITEM_ASSIGNMENT: &str = "v1/catalog/market-items/assign";
const ITEM_ASSIGNMENT_STATUS: &str = "v1/catalog/market-items/status";
const PROPOSAL_REVIEW: &str = "v1/catalog/offer-proposals/review";
const PROPOSAL_STATUS: &str = "v1/catalog/offer-proposals/status";
const PENDING_PROPOSALS: &str = "v1/catalog/offer-proposals/pending";
const APPROVALS: &str = "v1/catalog/market-offer-approvals";
const DECLINE: &str = "v1/catalog/market-offer-proposals/decline";
const APPROVAL_STATUS: &str = "v1/catalog/market-offer-approvals/status";

/// A client for the private Catalog listener using its pinned operator identity.
#[derive(Clone)]
pub struct CatalogOperator(PrivateOperator);

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct MarketItemAssignment {
    pub store: u32,
    pub item: u8,
    pub seller: u32,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct MarketItemScope {
    pub store: u32,
    pub item: u8,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct MarketItemAssignmentStatus {
    pub seller: u32,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct OfferProposalScope {
    pub store: u32,
    pub item: u8,
    pub revision: u32,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OfferProposalTerms {
    pub item: u8,
    pub seller: u32,
    pub revision: u32,
    pub unit_price_minor: u64,
    pub return_window_seconds: u32,
}

#[derive(Serialize)]
struct MarketOfferDecline<'a> {
    store: u32,
    #[serde(flatten)]
    terms: &'a OfferProposalTerms,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OfferProposalAuthor {
    pub subject: u32,
    pub installation: u32,
    pub attachment_revision: u32,
    pub policy_version: u64,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OfferProposalReview {
    pub terms: OfferProposalTerms,
    pub author: OfferProposalAuthor,
    pub confirmation_limit_seconds: Option<u32>,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum OfferProposalState {
    Pending,
    Approved,
    Declined,
    Superseded,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct OfferProposalStatus {
    pub state: OfferProposalState,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PendingOfferProposalQuery {
    pub store: u32,
    pub seller: u32,
    pub after_item: u8,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PendingOfferProposalPage {
    pub proposals: Vec<OfferProposalReview>,
    pub next_after_item: Option<u8>,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct MarketSellerScope {
    pub store: u32,
    pub installation: u32,
    pub seller: u32,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MarketSellerRegistration {
    #[serde(flatten)]
    pub scope: MarketSellerScope,
    pub attachment_revision: u32,
    pub version: u32,
    pub enabled: bool,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MarketSellerRegistrationStatus {
    pub version: u32,
    pub attachment_revision: u32,
    pub enabled: bool,
    pub current_attachment_revision: Option<u32>,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct MarketOfferScope {
    pub store: u32,
    pub installation: u32,
    pub item: u8,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MarketOfferApproval {
    #[serde(flatten)]
    pub scope: MarketOfferScope,
    pub attachment_revision: u32,
    pub seller_version: u32,
    pub seller: u32,
    pub revision: u32,
    pub unit_price_minor: u64,
    pub return_window_seconds: u32,
    pub version: u32,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MarketOfferApprovalStatus {
    pub version: u32,
    pub attachment_revision: u32,
    pub seller_version: u32,
    pub offer_revision: u32,
    pub seller: u32,
    pub unit_price_minor: u64,
    pub return_window_seconds: u32,
    pub visible: bool,
    pub current_attachment_revision: Option<u32>,
}

impl CatalogOperator {
    /// Use the configured private CA and a PEM certificate chain and private key.
    pub fn new(origin: &str, root_pem: &[u8], identity_pem: &[u8]) -> Result<Self, Error> {
        PrivateOperator::new(origin, root_pem, identity_pem).map(Self)
    }

    /// Assign an unpublished item to an enrolled seller. The exact request can be replayed.
    pub async fn assign_market_item(&self, request: &MarketItemAssignment) -> Result<(), Error> {
        self.0.submit(ITEM_ASSIGNMENT, request).await
    }

    /// Read the assigned seller before retrying an uncertain item assignment.
    pub async fn market_item_assignment_status(
        &self,
        scope: MarketItemScope,
    ) -> Result<Option<MarketItemAssignmentStatus>, Error> {
        self.0
            .post(ITEM_ASSIGNMENT_STATUS, &scope)
            .await?
            .optional(Some("assignment_not_found"))
    }

    /// Read the immutable seller proposal and its recorded author before approval.
    pub async fn offer_proposal(
        &self,
        scope: OfferProposalScope,
    ) -> Result<Option<OfferProposalReview>, Error> {
        self.0
            .post(PROPOSAL_REVIEW, &scope)
            .await?
            .optional(Some("proposal_not_found"))
    }

    /// Read a recorded decision independently of the proposal's current visibility.
    pub async fn offer_proposal_status(
        &self,
        scope: OfferProposalScope,
    ) -> Result<Option<OfferProposalStatus>, Error> {
        self.0
            .post(PROPOSAL_STATUS, &scope)
            .await?
            .optional(Some("proposal_not_found"))
    }

    /// List a seller's pending proposals by item. Start with `after_item` set to zero.
    pub async fn pending_offer_proposals(
        &self,
        query: PendingOfferProposalQuery,
    ) -> Result<PendingOfferProposalPage, Error> {
        self.0.post(PENDING_PROPOSALS, &query).await?.required()
    }

    /// Register or disable an existing Exchange seller in the reviewed installation.
    pub async fn set_market_seller(&self, request: &MarketSellerRegistration) -> Result<(), Error> {
        self.0.submit(SELLERS, request).await
    }

    /// Read the last committed registration before retrying an uncertain write.
    pub async fn market_seller_status(
        &self,
        scope: MarketSellerScope,
    ) -> Result<Option<MarketSellerRegistrationStatus>, Error> {
        self.0
            .post(SELLER_STATUS, &scope)
            .await?
            .optional(Some("registration_not_found"))
    }

    /// Approve exact seller-authored terms and Market visibility together.
    pub async fn approve_market_offer(&self, request: &MarketOfferApproval) -> Result<(), Error> {
        self.0.submit(APPROVALS, request).await
    }

    /// Decline the exact pending terms of an assigned Market item.
    pub async fn decline_market_offer_proposal(
        &self,
        store: u32,
        terms: &OfferProposalTerms,
    ) -> Result<(), Error> {
        self.0
            .submit(DECLINE, &MarketOfferDecline { store, terms })
            .await
    }

    /// Read the last committed approval, including one that is no longer visible.
    pub async fn market_offer_status(
        &self,
        scope: MarketOfferScope,
    ) -> Result<Option<MarketOfferApprovalStatus>, Error> {
        self.0
            .post(APPROVAL_STATUS, &scope)
            .await?
            .optional(Some("approval_not_found"))
    }
}

#[cfg(test)]
mod tests;
