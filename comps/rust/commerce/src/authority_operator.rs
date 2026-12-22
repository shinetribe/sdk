use crate::{ApplicationPurchaseTerms, Error, Scope, private_operator::PrivateOperator};
use serde::{Deserialize, Serialize};

const MARKET_SELLER_ACCOUNT: &str = "v1/authority/market/seller-account";
const MARKET_SELLER_ACCOUNT_STATUS: &str = "v1/authority/market/seller-account/status";
const MARKET_SELLER_BY_REVIEW: &str = "v1/authority/market/seller-account/by-review";
const MARKET_SELLER_SCOPE: &str = "v1/authority/market/seller-scope";
const APPLICATION_FULFILLMENT_STATUS: &str =
    "v1/authority/application-purchases/fulfillment/status";
const BILLING_PAYER: &str = "v1/authority/billing/payer";
const BILLING_PAYER_STATUS: &str = "v1/authority/billing/payer/status";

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

/// The reviewed seller's Commerce-to-RBAC mapping and its first policy version.
#[derive(Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MarketSellerPolicyMapping {
    pub store: u32,
    pub domain: String,
    pub approval: String,
    pub subject: u32,
    pub principal: String,
    pub seller: u32,
    pub resource: String,
    pub organization: u32,
    pub minimum_policy_version: u64,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct BillingPayerScope {
    pub subject: u32,
    pub installation: u32,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BillingPayerBinding {
    pub subject: u32,
    pub installation: u32,
    pub store: u32,
    pub attachment_revision: u32,
    #[serde(deserialize_with = "Deserialize::deserialize")]
    pub payer: Option<u32>,
    pub revision: u32,
}

#[derive(Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BillingPayerBindingStatus {
    pub revision: u32,
    pub attachment_revision: u32,
    #[serde(deserialize_with = "Deserialize::deserialize")]
    pub payer: Option<u32>,
    pub current_attachment_revision: Option<u32>,
    pub current_store: Option<u32>,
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

    /// Set or revoke the payer for the reviewed subject and installation.
    pub async fn bind_billing_payer(&self, request: &BillingPayerBinding) -> Result<(), Error> {
        self.0.submit(BILLING_PAYER, request).await
    }

    /// Add the mapping for an enrolled seller. Commerce authorizes Offers only
    /// after the required RBAC snapshot arrives and its grants allow the action.
    pub async fn map_market_seller(
        &self,
        mapping: &MarketSellerPolicyMapping,
    ) -> Result<(), Error> {
        self.0.submit(MARKET_SELLER_SCOPE, mapping).await
    }

    /// Read the recorded binding with the current attachment scope.
    pub async fn billing_payer_status(
        &self,
        scope: BillingPayerScope,
    ) -> Result<Option<BillingPayerBindingStatus>, Error> {
        self.0
            .post(BILLING_PAYER_STATUS, &scope)
            .await?
            .optional(Some("binding_not_found"))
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
    use crate::private_operator::accepted;
    use crate::tests::response;
    use serde_json::json;

    #[test]
    fn market_seller_mapping_preserves_review_and_policy_version() {
        let fixtures: serde_json::Value = serde_json::from_str(include_str!(
            "../../../../test/conformance/commerce-catalog-operator.json"
        ))
        .unwrap();
        let scenario = &fixtures["mapMarketSeller"];
        let mapping = MarketSellerPolicyMapping {
            store: 1,
            domain: "commerce".into(),
            approval: "review:orchard-23".into(),
            subject: 4,
            principal: "merchant:user:orchard".into(),
            seller: 23,
            resource: "account:23".into(),
            organization: 3,
            minimum_policy_version: 2,
        };
        assert_eq!(serde_json::to_value(mapping).unwrap(), scenario["request"]);
        accepted(response(scenario)).unwrap();
    }

    #[test]
    fn payer_binding_requires_explicit_revocation() {
        let mut request = json!({
            "subject": 1, "installation": 2, "store": 3,
            "attachmentRevision": 4, "revision": 5, "payer": null,
        });
        let binding: BillingPayerBinding = serde_json::from_value(request.clone()).unwrap();
        assert_eq!(serde_json::to_value(binding).unwrap(), request);
        request.as_object_mut().unwrap().remove("payer");
        assert!(serde_json::from_value::<BillingPayerBinding>(request).is_err());
    }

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
