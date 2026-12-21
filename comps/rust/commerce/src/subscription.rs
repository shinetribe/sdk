use reqwest::StatusCode;
use serde::{Deserialize, Serialize};

use super::{Client, Error, Scope, ServiceError};

#[derive(Clone, Copy, Debug, Serialize)]
pub struct SubscriptionSelection {
    #[serde(flatten)]
    pub scope: Scope,
    pub item: u8,
    pub revision: u32,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SubscriptionEnrollment {
    #[serde(flatten)]
    pub selection: SubscriptionSelection,
    pub max_amount_minor: u64,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SubscriptionPlanChange<'a> {
    #[serde(flatten)]
    pub enrollment: SubscriptionEnrollment,
    pub generation: u32,
    pub reference: &'a str,
    pub due: u64,
    pub expected_version: u32,
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum PlanCadence {
    Fixed { seconds: u64 },
    Calendar { months: u8 },
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SubscriptionPlan {
    pub seller: u32,
    pub amount_minor: u64,
    pub cadence: PlanCadence,
    pub refund_window_seconds: Option<u32>,
    pub late_window_seconds: Option<u32>,
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SubscriptionPeriod {
    pub start: u64,
    pub end: u64,
    pub revision: u32,
    pub amount_minor: u64,
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SubscriptionRenewal {
    Scheduled,
    Cancelled,
    Lapsed,
    AwaitingConsent,
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SubscriptionStatus {
    pub generation: u32,
    pub revision: u32,
    pub amount_minor: u64,
    pub paid_through: u64,
    pub has_access: bool,
    pub renewal: SubscriptionRenewal,
}

#[derive(Clone, Copy, Debug, Deserialize)]
pub struct SubscriptionRenewalTarget {
    pub due: u64,
    pub version: u32,
}

#[derive(Serialize)]
struct SubscriptionLookup {
    #[serde(flatten)]
    scope: Scope,
    item: u8,
    #[serde(skip_serializing_if = "Option::is_none")]
    generation: Option<u32>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Reenrollment<'a> {
    #[serde(flatten)]
    terms: &'a SubscriptionEnrollment,
    expected_generation: u32,
}

impl Client {
    pub async fn quote_subscription(
        &self,
        session: &str,
        selection: &SubscriptionSelection,
    ) -> Result<SubscriptionPlan, Error> {
        self.send("v1/subscription/quote", session, selection)
            .await?
            .required()
    }

    pub async fn subscription_status(
        &self,
        session: &str,
        scope: Scope,
        item: u8,
    ) -> Result<Option<SubscriptionStatus>, Error> {
        self.send(
            "v1/subscription/status",
            session,
            &SubscriptionLookup {
                scope,
                item,
                generation: None,
            },
        )
        .await?
        .required()
    }

    pub async fn enroll_subscription(
        &self,
        session: &str,
        terms: &SubscriptionEnrollment,
    ) -> Result<SubscriptionPeriod, Error> {
        self.send("v1/subscription/enroll", session, terms)
            .await?
            .required()
    }

    pub async fn reenroll_subscription(
        &self,
        session: &str,
        terms: &SubscriptionEnrollment,
        expected_generation: u32,
    ) -> Result<SubscriptionPeriod, Error> {
        self.send(
            "v1/subscription/reenroll",
            session,
            &Reenrollment {
                terms,
                expected_generation,
            },
        )
        .await?
        .required()
    }

    pub async fn subscription_renewal_target(
        &self,
        session: &str,
        scope: Scope,
        item: u8,
        generation: u32,
    ) -> Result<Option<SubscriptionRenewalTarget>, Error> {
        let response = self
            .send(
                "v1/subscription/plan-change-target",
                session,
                &SubscriptionLookup {
                    scope,
                    item,
                    generation: Some(generation),
                },
            )
            .await?;
        if response.status == StatusCode::NOT_FOUND
            && serde_json::from_slice::<ServiceError>(&response.body)
                .is_ok_and(|problem| problem.error == "renewal_missing")
        {
            return Ok(None);
        }
        response.required().map(Some)
    }

    pub async fn accept_subscription_plan_change(
        &self,
        session: &str,
        change: &SubscriptionPlanChange<'_>,
    ) -> Result<u32, Error> {
        #[derive(Deserialize)]
        struct Accepted {
            version: u32,
        }
        self.send("v1/subscription/accept-plan-change", session, change)
            .await?
            .required::<Accepted>()
            .map(|accepted| accepted.version)
    }

    pub async fn cancel_subscription(
        &self,
        session: &str,
        scope: Scope,
        item: u8,
        generation: u32,
    ) -> Result<u64, Error> {
        #[derive(Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct Cancellation {
            paid_through: u64,
        }
        self.send(
            "v1/subscription/cancel",
            session,
            &SubscriptionLookup {
                scope,
                item,
                generation: Some(generation),
            },
        )
        .await?
        .required::<Cancellation>()
        .map(|cancelled| cancelled.paid_through)
    }
}
