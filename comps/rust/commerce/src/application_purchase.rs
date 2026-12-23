use serde::{Deserialize, Serialize};

use super::{Client, Error, Receipt, ReceiptLookup, Scope};

/// The exact terms binding a prepaid purchase to an application resource.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ApplicationPurchaseTerms {
    pub resource_ref: String,
    pub item: u8,
    pub revision: u32,
    pub seller: u32,
    pub amount_minor: u64,
}

#[derive(Debug, Serialize)]
pub struct ApplicationPurchase<'a> {
    #[serde(flatten)]
    pub scope: Scope,
    pub reference: &'a str,
    #[serde(flatten)]
    pub terms: &'a ApplicationPurchaseTerms,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq)]
#[serde(rename_all = "camelCase")]
pub enum ApplicationPurchaseState {
    Payable,
    Paid,
    Expired,
    Declined,
}

#[derive(Debug, Deserialize)]
pub struct ApplicationPurchaseReview {
    pub terms: ApplicationPurchaseTerms,
    pub state: ApplicationPurchaseState,
    /// Commerce has recorded successful provisioning for the original purchase.
    #[serde(default)]
    pub fulfilled: bool,
}

#[derive(Deserialize)]
struct PurchaseIdentity {
    #[serde(flatten)]
    scope: Scope,
    reference: String,
}

impl PurchaseIdentity {
    fn matches(&self, scope: Scope, reference: &str) -> bool {
        self.scope == scope && self.reference == reference
    }
}

#[derive(Deserialize)]
struct IdentifiedPurchaseReview {
    #[serde(flatten)]
    identity: PurchaseIdentity,
    #[serde(flatten)]
    review: ApplicationPurchaseReview,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct AcceptanceReceipt {
    #[serde(flatten)]
    identity: PurchaseIdentity,
    #[serde(flatten)]
    terms: ApplicationPurchaseTerms,
    payer_binding_revision: u32,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ApplicationPurchaseOutcome {
    pub refunded_minor: u64,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ApplicationPurchaseRecoveryEvidence {
    pub resource_ref: String,
    pub provider_operation: String,
    pub provider_release: String,
    pub observed_resource: Option<String>,
    pub evidence_ref: String,
    pub fulfilled: bool,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ApplicationPurchaseRecoveryReviewer {
    pub subject: u32,
    pub installation: u32,
    pub attachment_revision: u32,
    pub policy_version: u64,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ApplicationPurchaseRecoveryReceipt {
    #[serde(flatten)]
    pub scope: Scope,
    pub reference: String,
    pub original_installation: u32,
    pub original_attachment_revision: u32,
    pub reviewer: ApplicationPurchaseRecoveryReviewer,
    pub decided_at: u64,
    pub refunded_minor: u64,
    #[serde(flatten)]
    pub evidence: ApplicationPurchaseRecoveryEvidence,
}

#[derive(Serialize)]
struct RecoveryRequest<'a> {
    #[serde(flatten)]
    lookup: ReceiptLookup<'a>,
    #[serde(flatten)]
    evidence: &'a ApplicationPurchaseRecoveryEvidence,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct FulfillmentReceipt {
    #[serde(flatten)]
    scope: Scope,
    reference: String,
    fulfilled: bool,
    refunded_minor: u64,
}

#[derive(Serialize)]
struct Finish<'a> {
    #[serde(flatten)]
    lookup: ReceiptLookup<'a>,
    fulfilled: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct PurchaseAcceptance<'a, 'terms> {
    #[serde(flatten)]
    purchase: &'a ApplicationPurchase<'terms>,
    #[serde(skip_serializing_if = "Option::is_none")]
    payer_binding_revision: Option<u32>,
}

impl Client {
    pub async fn prepare_application_purchase(
        &self,
        session: &str,
        purchase: &ApplicationPurchase<'_>,
    ) -> Result<(), Error> {
        self.send("v1/application-purchases/prepare", session, purchase)
            .await?
            .required()
    }

    pub async fn review_application_purchase(
        &self,
        session: &str,
        scope: Scope,
        reference: &str,
    ) -> Result<ApplicationPurchaseReview, Error> {
        self.send(
            "v1/application-purchases/review",
            session,
            &ReceiptLookup { scope, reference },
        )
        .await?
        .required()
    }

    /// Review the exact purchase, distinguishing a missing purchase from an unavailable route.
    pub async fn review_application_purchase_with_identity(
        &self,
        session: &str,
        scope: Scope,
        reference: &str,
    ) -> Result<Option<ApplicationPurchaseReview>, Error> {
        let response: Option<IdentifiedPurchaseReview> = self
            .send(
                "v1/application-purchases/review-with-identity",
                session,
                &ReceiptLookup { scope, reference },
            )
            .await?
            .optional(Some("purchase_missing"))?;
        response
            .map(|response| {
                if response.identity.matches(scope, reference) {
                    Ok(response.review)
                } else {
                    Err(Error::InvalidResponse)
                }
            })
            .transpose()
    }

    pub async fn accept_application_purchase(
        &self,
        session: &str,
        purchase: &ApplicationPurchase<'_>,
    ) -> Result<Receipt, Error> {
        self.submit_application_purchase(session, purchase, None)
            .await
    }

    /// Accept only under the payer binding the buyer reviewed.
    pub async fn accept_application_purchase_for_binding(
        &self,
        session: &str,
        purchase: &ApplicationPurchase<'_>,
        payer_binding_revision: u32,
    ) -> Result<Receipt, Error> {
        self.submit_application_purchase(session, purchase, Some(payer_binding_revision))
            .await
    }

    /// Accept only under the reviewed binding and confirm the exact purchase and terms.
    pub async fn accept_application_purchase_with_receipt(
        &self,
        session: &str,
        purchase: &ApplicationPurchase<'_>,
        payer_binding_revision: u32,
    ) -> Result<Receipt, Error> {
        let receipt: AcceptanceReceipt = self
            .send(
                "v1/application-purchases/accept-with-receipt",
                session,
                &PurchaseAcceptance {
                    purchase,
                    payer_binding_revision: Some(payer_binding_revision),
                },
            )
            .await?
            .required()?;
        if !receipt.identity.matches(purchase.scope, purchase.reference)
            || &receipt.terms != purchase.terms
            || receipt.payer_binding_revision != payer_binding_revision
        {
            return Err(Error::InvalidResponse);
        }
        Ok(Receipt {
            amount_minor: receipt.terms.amount_minor,
        })
    }

    async fn submit_application_purchase(
        &self,
        session: &str,
        purchase: &ApplicationPurchase<'_>,
        payer_binding_revision: Option<u32>,
    ) -> Result<Receipt, Error> {
        let receipt: Receipt = self
            .send(
                "v1/application-purchases/accept",
                session,
                &PurchaseAcceptance {
                    purchase,
                    payer_binding_revision,
                },
            )
            .await?
            .required()?;
        if receipt.amount_minor != purchase.terms.amount_minor {
            return Err(Error::InvalidResponse);
        }
        Ok(receipt)
    }

    pub async fn application_purchase_receipt(
        &self,
        session: &str,
        scope: Scope,
        reference: &str,
    ) -> Result<Option<ApplicationPurchaseTerms>, Error> {
        self.send(
            "v1/application-purchases/receipt",
            session,
            &ReceiptLookup { scope, reference },
        )
        .await?
        .decode(true)
    }

    pub async fn finish_application_purchase(
        &self,
        session: &str,
        scope: Scope,
        reference: &str,
        fulfilled: bool,
    ) -> Result<ApplicationPurchaseOutcome, Error> {
        self.send(
            "v1/application-purchases/finish",
            session,
            &Finish {
                lookup: ReceiptLookup { scope, reference },
                fulfilled,
            },
        )
        .await?
        .required()
    }

    /// Finish or replay fulfillment and require a receipt for the original request.
    pub async fn finish_application_purchase_with_receipt(
        &self,
        session: &str,
        scope: Scope,
        reference: &str,
        fulfilled: bool,
    ) -> Result<ApplicationPurchaseOutcome, Error> {
        let receipt: FulfillmentReceipt = self
            .send(
                "v1/application-purchases/finish-with-receipt",
                session,
                &Finish {
                    lookup: ReceiptLookup { scope, reference },
                    fulfilled,
                },
            )
            .await?
            .required()?;
        if receipt.scope != scope
            || receipt.reference != reference
            || receipt.fulfilled != fulfilled
        {
            return Err(Error::InvalidResponse);
        }
        Ok(ApplicationPurchaseOutcome {
            refunded_minor: receipt.refunded_minor,
        })
    }

    pub async fn retire_expired_application_purchase(
        &self,
        session: &str,
        scope: Scope,
        reference: &str,
    ) -> Result<(), Error> {
        self.send(
            "v1/application-purchases/retire",
            session,
            &ReceiptLookup { scope, reference },
        )
        .await?
        .required()
    }

    /// Record or replay a delegated decision after independently reconciling provider evidence.
    pub async fn recover_application_purchase(
        &self,
        session: &str,
        scope: Scope,
        reference: &str,
        evidence: &ApplicationPurchaseRecoveryEvidence,
    ) -> Result<ApplicationPurchaseRecoveryReceipt, Error> {
        let receipt: ApplicationPurchaseRecoveryReceipt = self
            .send(
                "v1/application-purchases/recover",
                session,
                &RecoveryRequest {
                    lookup: ReceiptLookup { scope, reference },
                    evidence,
                },
            )
            .await?
            .required()?;
        if receipt.scope != scope || receipt.reference != reference || receipt.evidence != *evidence {
            return Err(Error::InvalidResponse);
        }
        Ok(receipt)
    }
}
