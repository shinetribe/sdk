use crate::{ApplicationPurchaseTerms, Error, Scope, private_operator::PrivateOperator};
use serde::{Deserialize, Serialize};

const MARKET_SELLER_ACCOUNT: &str = "v1/authority/market/seller-account";
const MARKET_SELLER_ACCOUNT_STATUS: &str = "v1/authority/market/seller-account/status";
const MARKET_SELLER_BY_REVIEW: &str = "v1/authority/market/seller-account/by-review";
const APPLICATION_FULFILLMENT_STATUS: &str =
    "v1/authority/application-purchases/fulfillment/status";

/// A client for the private Authority listener using its pinned operator identity.
#[derive(Clone)]
pub struct AuthorityOperator(PrivateOperator);

#[derive(Serialize)]
pub struct MarketSellerEnrollment<'a> {
    pub store: u32,
    pub seller: u32,
    /// Opaque reference to completed onboarding review.
    pub approval: &'a str,
}

#[derive(Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct MarketSellerEnrollmentStatus {
    pub approval: String,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ApplicationFulfillmentState {
    Prepared,
    Expired,
    AwaitingFulfillment,
    Fulfilled,
    Declined,
    Retired,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ApplicationFulfillmentStatus {
    pub installation: u32,
    pub attachment_revision: u32,
    pub state: ApplicationFulfillmentState,
    /// The terms stored on the original purchase, when supplied by Authority.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub terms: Option<ApplicationPurchaseTerms>,
}

#[derive(Serialize)]
struct FulfillmentLookup<'a> {
    #[serde(flatten)]
    scope: Scope,
    reference: &'a str,
}

impl AuthorityOperator {
    /// Use the configured private CA and a PEM certificate chain and private key.
    pub fn new(origin: &str, root_pem: &[u8], identity_pem: &[u8]) -> Result<Self, Error> {
        PrivateOperator::new(origin, root_pem, identity_pem).map(Self)
    }

    /// Enroll a reviewed receiving account. Retry an uncertain result with the same request.
    pub async fn enroll_market_seller(
        &self,
        request: &MarketSellerEnrollment<'_>,
    ) -> Result<(), Error> {
        self.0.submit(MARKET_SELLER_ACCOUNT, request).await
    }

    /// Read the review reference committed for an enrolled account.
    pub async fn market_seller_enrollment(
        &self,
        store: u32,
        seller: u32,
    ) -> Result<Option<MarketSellerEnrollmentStatus>, Error> {
        #[derive(Serialize)]
        struct EnrollmentScope {
            store: u32,
            seller: u32,
        }
        self.0
            .post(
                MARKET_SELLER_ACCOUNT_STATUS,
                &EnrollmentScope { store, seller },
            )
            .await?
            .optional(Some("seller_enrollment_not_found"))
    }

    /// Find the receiving account already enrolled under a completed review.
    pub async fn market_seller_by_review(
        &self,
        store: u32,
        approval: &str,
    ) -> Result<Option<u32>, Error> {
        #[derive(Serialize)]
        struct ReviewScope<'a> {
            store: u32,
            approval: &'a str,
        }
        #[derive(Deserialize)]
        struct SellerAccount {
            seller: u32,
        }
        let account: Option<SellerAccount> = self
            .0
            .post(MARKET_SELLER_BY_REVIEW, &ReviewScope { store, approval })
            .await?
            .optional(Some("seller_enrollment_not_found"))?;
        Ok(account.map(|account| account.seller))
    }

    /// Read the recorded outcome and original application attachment for a purchase.
    pub async fn application_fulfillment_status(
        &self,
        scope: Scope,
        reference: &str,
    ) -> Result<Option<ApplicationFulfillmentStatus>, Error> {
        self.0
            .post(
                APPLICATION_FULFILLMENT_STATUS,
                &FulfillmentLookup { scope, reference },
            )
            .await?
            .optional(Some("purchase_missing"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::response;
    use serde_json::json;

    #[test]
    fn fulfillment_status_reports_the_original_attachment_and_pending_state() {
        let lookup = FulfillmentLookup {
            scope: Scope { store: 1, payer: 4 },
            reference: "site-purchase",
        };
        assert_eq!(
            serde_json::to_value(lookup).unwrap(),
            json!({"store": 1, "payer": 4, "reference": "site-purchase"}),
        );
        let status = response(&json!({
            "status": 200,
            "response": {"installation": 3, "attachmentRevision": 2, "state": "awaitingFulfillment"}
        }));
        assert_eq!(
            status.optional(Some("purchase_missing")).unwrap(),
            Some(ApplicationFulfillmentStatus {
                installation: 3,
                attachment_revision: 2,
                state: ApplicationFulfillmentState::AwaitingFulfillment,
                terms: None,
            }),
        );
    }
}
