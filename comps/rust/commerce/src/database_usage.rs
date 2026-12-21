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

impl Client {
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
