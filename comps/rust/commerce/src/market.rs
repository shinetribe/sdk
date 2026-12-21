use super::{Client, Error, Scope, StoreLookup};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct MarketSession {
    pub actor: u32,
    pub installation: u32,
    pub attachment_revision: u32,
}

#[derive(Debug, Deserialize, Eq, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct MarketListing {
    pub item: u8,
    pub revision: u32,
    pub seller: u32,
    pub unit_price_minor: u64,
    pub return_window_seconds: u32,
}

#[derive(Debug, Deserialize, Eq, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct MarketListings {
    pub listings: Vec<MarketListing>,
    pub next_after_item: Option<u8>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ListingsLookup {
    #[serde(flatten)]
    scope: Scope,
    after_item: u8,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
pub struct MarketCheckoutLine {
    pub item: u8,
    pub revision: u32,
    pub quantity: u8,
}

/// Retain the reference and exact accepted terms to recover an uncertain checkout.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MarketCheckout<'a> {
    #[serde(flatten)]
    pub scope: Scope,
    pub attachment_revision: u32,
    pub reference: &'a str,
    pub lines: &'a [MarketCheckoutLine],
    pub amount_minor: u64,
}

#[derive(Debug, Deserialize, Eq, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct MarketReceiptLine {
    pub item: u8,
    pub revision: u32,
    pub seller: u32,
    pub quantity: u8,
    pub amount_minor: u64,
    pub return_window_seconds: u32,
}

#[derive(Debug, Deserialize, Eq, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct MarketReceipt {
    pub lines: Vec<MarketReceiptLine>,
    pub amount_minor: u64,
}

#[derive(Debug, Deserialize, Eq, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct MarketOrder {
    pub reference: String,
    pub paid_at: u64,
    pub amount_minor: u64,
}

#[derive(Debug, Deserialize, Eq, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct MarketOrders {
    pub orders: Vec<MarketOrder>,
    pub next_before: Option<u64>,
}

#[derive(Serialize)]
struct OrdersLookup {
    #[serde(flatten)]
    scope: Scope,
    before: u64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct MarketReceiptLookup<'a> {
    #[serde(flatten)]
    scope: Scope,
    attachment_revision: u32,
    reference: &'a str,
}

impl Client {
    pub async fn market_session(&self, session: &str, store: u32) -> Result<MarketSession, Error> {
        self.send("v1/market/session", session, &StoreLookup { store })
            .await?
            .required()
    }

    /// Start at zero, then pass each returned `next_after_item`.
    pub async fn market_listings(
        &self,
        session: &str,
        scope: Scope,
        after_item: u8,
    ) -> Result<MarketListings, Error> {
        self.send(
            "v1/market/listings",
            session,
            &ListingsLookup { scope, after_item },
        )
        .await?
        .required()
    }

    pub async fn market_checkout(
        &self,
        session: &str,
        checkout: &MarketCheckout<'_>,
    ) -> Result<MarketReceipt, Error> {
        self.send("v1/market/checkout", session, checkout)
            .await?
            .required()
    }

    /// `None` means Commerce explicitly reported a missing Market receipt.
    pub async fn market_receipt(
        &self,
        session: &str,
        scope: Scope,
        attachment_revision: u32,
        reference: &str,
    ) -> Result<Option<MarketReceipt>, Error> {
        self.send(
            "v1/market/receipt",
            session,
            &MarketReceiptLookup {
                scope,
                attachment_revision,
                reference,
            },
        )
        .await?
        .optional(Some("market_receipt_missing"))
    }

    /// Retire an unused reference so it cannot be paid by a delayed checkout.
    pub async fn retire_market_checkout(
        &self,
        session: &str,
        scope: Scope,
        attachment_revision: u32,
        reference: &str,
    ) -> Result<(), Error> {
        #[derive(Deserialize)]
        struct Retirement {
            retired: bool,
        }
        let result: Retirement = self
            .send(
                "v1/market/checkout/retire",
                session,
                &MarketReceiptLookup {
                    scope,
                    attachment_revision,
                    reference,
                },
            )
            .await?
            .required()?;
        if !result.retired {
            return Err(Error::InvalidResponse);
        }
        Ok(())
    }

    /// Start at zero, then pass each returned `next_before`.
    pub async fn market_orders(
        &self,
        session: &str,
        scope: Scope,
        before: u64,
    ) -> Result<MarketOrders, Error> {
        self.send("v1/market/orders", session, &OrdersLookup { scope, before })
            .await?
            .required()
    }
}

#[cfg(test)]
mod tests;
