use crate::{Error, private_operator::PrivateOperator};
use serde::{Deserialize, Serialize};

const MARKET_SELLER_ACCOUNT: &str = "v1/authority/market/seller-account";
const MARKET_SELLER_ACCOUNT_STATUS: &str = "v1/authority/market/seller-account/status";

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

#[derive(Debug, Deserialize, Eq, PartialEq)]
pub struct MarketSellerEnrollmentStatus {
    pub approval: String,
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
}
