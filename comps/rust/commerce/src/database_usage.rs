use serde::{Deserialize, Serialize};

use super::{Client, Error, Scope};

/// Price-free evidence for logical byte-seconds within one paid Site period.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DatabaseUsageObservation {
    #[serde(flatten)]
    pub scope: Scope,
    pub resource_ref: String,
    pub observation_id: String,
    /// Zero identifies enrollment. Renewals use their original due time.
    pub occurrence: u64,
    pub rate_card_revision: u32,
    pub usage_units: u64,
    pub window_start: u64,
    pub window_end: u64,
}

/// A per-observation preview at the paid plan's immutable rate.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DatabaseUsagePreview {
    pub currency: String,
    pub rate_card_revision: u32,
    pub recurring_minor: u64,
    pub metered_usage_units: u64,
    pub included_usage_units: u64,
    pub overage_usage_units: u64,
    pub overage_minor: u64,
    pub total_minor: u64,
}

#[derive(Deserialize)]
struct BoundDatabaseUsagePreview {
    observation: Option<DatabaseUsageObservation>,
    #[serde(flatten)]
    preview: DatabaseUsagePreview,
}

/// One paid database occurrence in the caller's Commerce scope.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DatabaseOverageScope {
    #[serde(flatten)]
    pub scope: Scope,
    pub resource_ref: String,
    pub occurrence: u64,
}

/// Paid-period terms and the latest accepted overage maximum, if any.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct DatabaseOverageReview {
    #[serde(flatten)]
    pub period: DatabaseOverageScope,
    pub rate_card_revision: u32,
    pub included_usage_units: u64,
    pub overage_minor_per_unit: u64,
    pub projected_overage_minor: u64,
    pub accepted_maximum_minor: u64,
    pub mandate_revision: u32,
    pub window_start: u64,
    pub window_end: u64,
    pub correction_deadline: u64,
    pub open: bool,
}

/// Explicit payer consent for the pinned rate and maximum in one paid occurrence.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DatabaseOverageMandate {
    #[serde(flatten)]
    pub period: DatabaseOverageScope,
    pub rate_card_revision: u32,
    pub mandate_revision: u32,
    pub maximum_minor: u64,
    pub payer_binding_revision: u32,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SiteScope<'a> {
    #[serde(flatten)]
    scope: Scope,
    resource_ref: &'a str,
}

impl DatabaseOverageReview {
    fn check_scope(&self, scope: Scope, resource_ref: &str) -> Result<(), Error> {
        if self.period.scope != scope
            || self.period.resource_ref != resource_ref
            || self.rate_card_revision == 0
            || self.window_start >= self.window_end
            || self.window_end >= self.correction_deadline
            || ((self.mandate_revision == 0) != (self.accepted_maximum_minor == 0))
        {
            return Err(Error::InvalidResponse);
        }
        Ok(())
    }
}

impl Client {
    pub async fn review_current_database_overage(
        &self,
        session: &str,
        scope: Scope,
        resource_ref: &str,
    ) -> Result<DatabaseOverageReview, Error> {
        let review: DatabaseOverageReview = self
            .send(
                "v1/application-subscriptions/database-usage/overage-review/current",
                session,
                &SiteScope {
                    scope,
                    resource_ref,
                },
            )
            .await?
            .required()?;
        review.check_scope(scope, resource_ref)?;
        Ok(review)
    }

    pub async fn review_database_overage(
        &self,
        session: &str,
        period: &DatabaseOverageScope,
    ) -> Result<DatabaseOverageReview, Error> {
        let review: DatabaseOverageReview = self
            .send(
                "v1/application-subscriptions/database-usage/overage-review",
                session,
                period,
            )
            .await?
            .required()?;
        review.check_scope(period.scope, &period.resource_ref)?;
        if review.period.occurrence != period.occurrence {
            return Err(Error::InvalidResponse);
        }
        Ok(review)
    }

    pub async fn authorize_database_overage(
        &self,
        session: &str,
        terms: &DatabaseOverageMandate,
    ) -> Result<(), Error> {
        self.send(
            "v1/application-subscriptions/database-usage/overage-mandate",
            session,
            terms,
        )
        .await?
        .required()
    }

    pub async fn preview_database_usage(
        &self,
        session: &str,
        observation: &DatabaseUsageObservation,
    ) -> Result<DatabaseUsagePreview, Error> {
        let bound: BoundDatabaseUsagePreview = self
            .send(
                "v1/application-subscriptions/database-usage",
                session,
                observation,
            )
            .await?
            .required()?;
        let preview = bound.preview;
        let accepted = bound.observation.ok_or(Error::UsagePreviewUnbound)?;
        if &accepted != observation
            || preview.rate_card_revision != observation.rate_card_revision
            || preview.metered_usage_units != observation.usage_units
            || preview.overage_usage_units
                != observation
                    .usage_units
                    .saturating_sub(preview.included_usage_units)
            || preview.recurring_minor.checked_add(preview.overage_minor)
                != Some(preview.total_minor)
        {
            return Err(Error::InvalidResponse);
        }
        Ok(preview)
    }
}
