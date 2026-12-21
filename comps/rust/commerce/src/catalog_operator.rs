use crate::{Error, Response, http_builder, https_origin, send_request};
use reqwest::{Certificate, Identity, Url};
use serde::{Deserialize, Serialize};

const SELLERS: &str = "v1/catalog/market-sellers";
const SELLER_STATUS: &str = "v1/catalog/market-sellers/status";
const APPROVALS: &str = "v1/catalog/market-offer-approvals";
const APPROVAL_STATUS: &str = "v1/catalog/market-offer-approvals/status";

/// A client for the private Catalog listener using its pinned operator identity.
#[derive(Clone)]
pub struct CatalogOperator {
    origin: Url,
    http: reqwest::Client,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
pub struct MarketSellerScope {
    pub store: u32,
    pub installation: u32,
    pub seller: u32,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MarketSellerRegistration {
    #[serde(flatten)]
    pub scope: MarketSellerScope,
    pub attachment_revision: u32,
    pub version: u32,
    pub enabled: bool,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct MarketSellerRegistrationStatus {
    pub version: u32,
    pub attachment_revision: u32,
    pub enabled: bool,
    pub current_attachment_revision: Option<u32>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
pub struct MarketOfferScope {
    pub store: u32,
    pub installation: u32,
    pub item: u8,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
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

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq)]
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
        let origin = https_origin(origin)?;
        let root = Certificate::from_pem(root_pem).map_err(Error::Transport)?;
        let identity = Identity::from_pem(identity_pem).map_err(Error::Transport)?;
        let http = http_builder()
            .no_proxy()
            .tls_built_in_root_certs(false)
            .add_root_certificate(root)
            .identity(identity)
            .build()
            .map_err(Error::Transport)?;
        Ok(Self { origin, http })
    }

    /// Register or disable an existing Exchange seller in the reviewed installation.
    pub async fn set_market_seller(&self, request: &MarketSellerRegistration) -> Result<(), Error> {
        accepted(self.post(SELLERS, request).await?)
    }

    /// Read the last committed registration before retrying an uncertain write.
    pub async fn market_seller_status(
        &self,
        scope: MarketSellerScope,
    ) -> Result<Option<MarketSellerRegistrationStatus>, Error> {
        self.post(SELLER_STATUS, &scope)
            .await?
            .optional(Some("registration_not_found"))
    }

    /// Approve exact seller-authored terms and Market visibility together.
    pub async fn approve_market_offer(&self, request: &MarketOfferApproval) -> Result<(), Error> {
        accepted(self.post(APPROVALS, request).await?)
    }

    /// Read the last committed approval, including one that is no longer visible.
    pub async fn market_offer_status(
        &self,
        scope: MarketOfferScope,
    ) -> Result<Option<MarketOfferApprovalStatus>, Error> {
        self.post(APPROVAL_STATUS, &scope)
            .await?
            .optional(Some("approval_not_found"))
    }

    async fn post(&self, path: &str, body: &impl Serialize) -> Result<Response, Error> {
        let endpoint = self.origin.join(path).map_err(|_| Error::InvalidOrigin)?;
        send_request(self.http.post(endpoint).json(body)).await
    }
}

fn accepted(response: Response) -> Result<(), Error> {
    #[derive(Deserialize)]
    struct Acknowledgment {
        accepted: bool,
    }
    if response.required::<Acknowledgment>()?.accepted {
        Ok(())
    } else {
        Err(Error::InvalidResponse)
    }
}

#[cfg(test)]
mod tests;
