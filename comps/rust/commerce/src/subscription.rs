use serde::{Deserialize, Serialize};

use super::{Client, Error, Scope};

mod identified;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct BoundConsent<T> {
    #[serde(flatten)]
    terms: T,
    payer_binding_revision: u32,
}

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

impl SubscriptionPeriod {
    fn check_terms(self, revision: u32, amount_minor: u64) -> Result<Self, Error> {
        if self.revision != revision || self.amount_minor != amount_minor || self.start >= self.end
        {
            return Err(Error::InvalidResponse);
        }
        Ok(self)
    }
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

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ApplicationSubscription<'a> {
    #[serde(flatten)]
    pub selection: SubscriptionSelection,
    pub resource_ref: &'a str,
    pub seller: u32,
    pub amount_minor: u64,
}

#[derive(Clone, Copy, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ApplicationPlanSelection<'a> {
    #[serde(flatten)]
    pub scope: Scope,
    pub resource_ref: &'a str,
    pub revision: u32,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ApplicationPlanChange<'a> {
    #[serde(flatten)]
    pub selection: ApplicationPlanSelection<'a>,
    pub reference: &'a str,
    pub due: u64,
    pub expected_version: u32,
    pub max_amount_minor: u64,
}

#[derive(Clone, Copy, Debug, Deserialize)]
pub struct ApplicationPlanChangeQuote {
    pub due: u64,
    pub version: u32,
    #[serde(default)]
    pub generation: u32,
    pub plan: SubscriptionPlan,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ApplicationReenrollment<'a> {
    #[serde(flatten)]
    pub selection: ApplicationPlanSelection<'a>,
    pub expected_generation: u32,
    pub amount_minor: u64,
}

#[derive(Clone, Copy, Debug, Deserialize)]
pub struct ApplicationReenrollmentQuote {
    pub generation: u32,
    pub plan: SubscriptionPlan,
}

#[derive(Deserialize)]
struct AcceptedPlanChange {
    version: u32,
}

impl AcceptedPlanChange {
    fn check_version(self, expected: u32) -> Result<u32, Error> {
        if self.version.checked_sub(1) != Some(expected) {
            return Err(Error::InvalidResponse);
        }
        Ok(self.version)
    }
}

#[derive(Serialize)]
struct ApplicationGeneration<'a> {
    #[serde(flatten)]
    resource: ApplicationLookup<'a>,
    generation: u32,
}

#[derive(Serialize)]
struct ApplicationGenerationChange<'a> {
    #[serde(flatten)]
    change: &'a ApplicationPlanChange<'a>,
    generation: u32,
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(tag = "state", rename_all = "camelCase")]
pub enum ApplicationSubscriptionReview {
    Payable {
        item: u8,
        revision: u32,
        plan: SubscriptionPlan,
    },
    Enrolled {
        status: SubscriptionStatus,
    },
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ApplicationSubscriptionAccess {
    pub has_access: bool,
    pub paid_through: u64,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq)]
#[serde(rename_all = "camelCase")]
pub enum SubscriptionRenewalEventKind {
    PaymentFailed,
    PaymentRecovered,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ApplicationRenewalEvent {
    pub sequence: u64,
    pub occurrence: u64,
    pub occurred_at: u64,
    pub plan_revision: u32,
    pub kind: SubscriptionRenewalEventKind,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ApplicationLookup<'a> {
    #[serde(flatten)]
    scope: Scope,
    resource_ref: &'a str,
}

#[derive(Serialize)]
struct RenewalLookup<'a> {
    #[serde(flatten)]
    application: ApplicationLookup<'a>,
    sequence: u64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct RenewalAcknowledgment<'a> {
    #[serde(flatten)]
    event: RenewalLookup<'a>,
    receipt_ref: &'a str,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RenewalResource {
    #[serde(flatten)]
    scope: Scope,
    resource_ref: String,
}

impl RenewalResource {
    fn matches(&self, scope: Scope, resource_ref: &str) -> bool {
        self.scope == scope && self.resource_ref == resource_ref
    }
}

#[derive(Deserialize)]
struct ScopedRenewalEvent {
    #[serde(flatten)]
    resource: RenewalResource,
    #[serde(deserialize_with = "Deserialize::deserialize")]
    event: Option<ApplicationRenewalEvent>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ScopedRenewalReceipt {
    #[serde(flatten)]
    resource: RenewalResource,
    sequence: u64,
    #[serde(deserialize_with = "Deserialize::deserialize")]
    receipt_ref: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Cancellation {
    paid_through: u64,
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

    pub async fn enroll_subscription_for_binding(
        &self,
        session: &str,
        terms: &SubscriptionEnrollment,
        payer_binding_revision: u32,
    ) -> Result<SubscriptionPeriod, Error> {
        self.send(
            "v1/subscription/enroll",
            session,
            &BoundConsent {
                terms,
                payer_binding_revision,
            },
        )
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
        self.send(
            "v1/subscription/plan-change-target",
            session,
            &SubscriptionLookup {
                scope,
                item,
                generation: Some(generation),
            },
        )
        .await?
        .optional(Some("renewal_missing"))
    }

    pub async fn reenroll_subscription_for_binding(
        &self,
        session: &str,
        terms: &SubscriptionEnrollment,
        expected_generation: u32,
        payer_binding_revision: u32,
    ) -> Result<SubscriptionPeriod, Error> {
        self.send(
            "v1/subscription/reenroll",
            session,
            &BoundConsent {
                terms: Reenrollment {
                    terms,
                    expected_generation,
                },
                payer_binding_revision,
            },
        )
        .await?
        .required()
    }

    pub async fn accept_subscription_plan_change(
        &self,
        session: &str,
        change: &SubscriptionPlanChange<'_>,
    ) -> Result<u32, Error> {
        self.submit_subscription_plan_change(session, change).await
    }

    pub async fn accept_subscription_plan_change_for_binding(
        &self,
        session: &str,
        change: &SubscriptionPlanChange<'_>,
        payer_binding_revision: u32,
    ) -> Result<u32, Error> {
        self.submit_subscription_plan_change(
            session,
            &BoundConsent {
                terms: change,
                payer_binding_revision,
            },
        )
        .await
    }

    async fn submit_subscription_plan_change(
        &self,
        session: &str,
        change: &impl Serialize,
    ) -> Result<u32, Error> {
        self.send("v1/subscription/accept-plan-change", session, change)
            .await?
            .required::<AcceptedPlanChange>()
            .map(|accepted| accepted.version)
    }

    pub async fn cancel_subscription(
        &self,
        session: &str,
        scope: Scope,
        item: u8,
        generation: u32,
    ) -> Result<u64, Error> {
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

    pub async fn prepare_application_subscription(
        &self,
        session: &str,
        request: &ApplicationSubscription<'_>,
    ) -> Result<(), Error> {
        self.send("v1/application-subscriptions/prepare", session, request)
            .await?
            .required()
    }

    pub async fn review_application_subscription(
        &self,
        session: &str,
        scope: Scope,
        resource_ref: &str,
    ) -> Result<ApplicationSubscriptionReview, Error> {
        self.send(
            "v1/application-subscriptions/review",
            session,
            &ApplicationLookup {
                scope,
                resource_ref,
            },
        )
        .await?
        .required()
    }

    pub async fn enroll_application_subscription(
        &self,
        session: &str,
        request: &ApplicationSubscription<'_>,
    ) -> Result<SubscriptionPeriod, Error> {
        self.submit_application_subscription(session, request, request)
            .await
    }

    pub async fn enroll_application_subscription_for_binding(
        &self,
        session: &str,
        request: &ApplicationSubscription<'_>,
        payer_binding_revision: u32,
    ) -> Result<SubscriptionPeriod, Error> {
        self.submit_application_subscription(
            session,
            request,
            &BoundConsent {
                terms: request,
                payer_binding_revision,
            },
        )
        .await
    }

    async fn submit_application_subscription(
        &self,
        session: &str,
        request: &ApplicationSubscription<'_>,
        body: &impl Serialize,
    ) -> Result<SubscriptionPeriod, Error> {
        let period: SubscriptionPeriod = self
            .send("v1/application-subscriptions/enroll", session, body)
            .await?
            .required()?;
        period.check_terms(request.selection.revision, request.amount_minor)
    }

    pub async fn application_subscription_access(
        &self,
        session: &str,
        scope: Scope,
        resource_ref: &str,
    ) -> Result<Option<ApplicationSubscriptionAccess>, Error> {
        self.send(
            "v1/application-subscriptions/access",
            session,
            &ApplicationLookup {
                scope,
                resource_ref,
            },
        )
        .await?
        .optional(Some("subscription_missing"))
    }

    pub async fn cancel_application_subscription(
        &self,
        session: &str,
        scope: Scope,
        resource_ref: &str,
    ) -> Result<u64, Error> {
        self.send(
            "v1/application-subscriptions/cancel",
            session,
            &ApplicationLookup {
                scope,
                resource_ref,
            },
        )
        .await?
        .required::<Cancellation>()
        .map(|cancelled| cancelled.paid_through)
    }

    pub async fn cancel_application_generation(
        &self,
        session: &str,
        scope: Scope,
        resource_ref: &str,
        generation: u32,
    ) -> Result<u64, Error> {
        self.send(
            "v1/application-subscriptions/cancel",
            session,
            &ApplicationGeneration {
                resource: ApplicationLookup {
                    scope,
                    resource_ref,
                },
                generation,
            },
        )
        .await?
        .required::<Cancellation>()
        .map(|cancelled| cancelled.paid_through)
    }

    pub async fn quote_application_plan_change(
        &self,
        session: &str,
        selection: &ApplicationPlanSelection<'_>,
    ) -> Result<ApplicationPlanChangeQuote, Error> {
        self.send(
            "v1/application-subscriptions/quote-plan-change",
            session,
            selection,
        )
        .await?
        .required()
    }

    pub async fn accept_application_plan_change(
        &self,
        session: &str,
        change: &ApplicationPlanChange<'_>,
        payer_binding_revision: u32,
    ) -> Result<u32, Error> {
        self.submit_application_plan_change(
            session,
            change,
            payer_binding_revision,
            change.expected_version,
        )
        .await
    }

    pub async fn accept_application_generation_plan_change(
        &self,
        session: &str,
        change: &ApplicationPlanChange<'_>,
        generation: u32,
        payer_binding_revision: u32,
    ) -> Result<u32, Error> {
        self.submit_application_plan_change(
            session,
            ApplicationGenerationChange { change, generation },
            payer_binding_revision,
            change.expected_version,
        )
        .await
    }

    async fn submit_application_plan_change(
        &self,
        session: &str,
        terms: impl Serialize,
        payer_binding_revision: u32,
        expected_version: u32,
    ) -> Result<u32, Error> {
        let accepted = self
            .send(
                "v1/application-subscriptions/accept-plan-change",
                session,
                &BoundConsent {
                    terms,
                    payer_binding_revision,
                },
            )
            .await?
            .required::<AcceptedPlanChange>()?;
        accepted.check_version(expected_version)
    }

    pub async fn quote_application_reenrollment(
        &self,
        session: &str,
        selection: &ApplicationPlanSelection<'_>,
    ) -> Result<ApplicationReenrollmentQuote, Error> {
        self.send(
            "v1/application-subscriptions/quote-reenrollment",
            session,
            selection,
        )
        .await?
        .required()
    }

    pub async fn reenroll_application_subscription(
        &self,
        session: &str,
        request: &ApplicationReenrollment<'_>,
        payer_binding_revision: u32,
    ) -> Result<SubscriptionPeriod, Error> {
        let period: SubscriptionPeriod = self
            .send(
                "v1/application-subscriptions/reenroll",
                session,
                &BoundConsent {
                    terms: request,
                    payer_binding_revision,
                },
            )
            .await?
            .required()?;
        period.check_terms(request.selection.revision, request.amount_minor)
    }

    pub async fn next_application_renewal_event(
        &self,
        session: &str,
        scope: Scope,
        resource_ref: &str,
    ) -> Result<Option<ApplicationRenewalEvent>, Error> {
        self.send(
            "v1/application-subscriptions/renewal-events/next",
            session,
            &ApplicationLookup {
                scope,
                resource_ref,
            },
        )
        .await?
        .required()
    }

    pub async fn acknowledge_application_renewal_event(
        &self,
        session: &str,
        scope: Scope,
        resource_ref: &str,
        sequence: u64,
        receipt_ref: &str,
    ) -> Result<(), Error> {
        self.send(
            "v1/application-subscriptions/renewal-events/ack",
            session,
            &RenewalAcknowledgment {
                event: RenewalLookup {
                    application: ApplicationLookup {
                        scope,
                        resource_ref,
                    },
                    sequence,
                },
                receipt_ref,
            },
        )
        .await?
        .required()
    }

    /// Read the receipt bound to a committed acknowledgment without advancing the queue.
    pub async fn application_renewal_event_receipt(
        &self,
        session: &str,
        scope: Scope,
        resource_ref: &str,
        sequence: u64,
    ) -> Result<Option<String>, Error> {
        #[derive(Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct Receipt {
            receipt_ref: String,
        }

        let receipt: Option<Receipt> = self
            .send(
                "v1/application-subscriptions/renewal-events/receipt",
                session,
                &RenewalLookup {
                    application: ApplicationLookup {
                        scope,
                        resource_ref,
                    },
                    sequence,
                },
            )
            .await?
            .required()?;
        Ok(receipt.map(|receipt| receipt.receipt_ref))
    }

    /// Verify the queue identity, including when Commerce reports it empty.
    pub async fn next_scoped_application_renewal_event(
        &self,
        session: &str,
        scope: Scope,
        resource_ref: &str,
    ) -> Result<Option<ApplicationRenewalEvent>, Error> {
        let response: ScopedRenewalEvent = self
            .send(
                "v1/application-subscriptions/renewal-events/next-with-identity",
                session,
                &ApplicationLookup {
                    scope,
                    resource_ref,
                },
            )
            .await?
            .required()?;
        if !response.resource.matches(scope, resource_ref) {
            return Err(Error::InvalidResponse);
        }
        Ok(response.event)
    }

    pub async fn acknowledge_scoped_application_renewal_event(
        &self,
        session: &str,
        scope: Scope,
        resource_ref: &str,
        sequence: u64,
        receipt_ref: &str,
    ) -> Result<(), Error> {
        let response: ScopedRenewalReceipt = self
            .send(
                "v1/application-subscriptions/renewal-events/ack-with-receipt",
                session,
                &RenewalAcknowledgment {
                    event: RenewalLookup {
                        application: ApplicationLookup {
                            scope,
                            resource_ref,
                        },
                        sequence,
                    },
                    receipt_ref,
                },
            )
            .await?
            .required()?;
        if !response.resource.matches(scope, resource_ref)
            || response.sequence != sequence
            || response.receipt_ref.as_deref() != Some(receipt_ref)
        {
            return Err(Error::InvalidResponse);
        }
        Ok(())
    }

    pub async fn scoped_application_renewal_event_receipt(
        &self,
        session: &str,
        scope: Scope,
        resource_ref: &str,
        sequence: u64,
    ) -> Result<Option<String>, Error> {
        let response: ScopedRenewalReceipt = self
            .send(
                "v1/application-subscriptions/renewal-events/receipt-with-identity",
                session,
                &RenewalLookup {
                    application: ApplicationLookup {
                        scope,
                        resource_ref,
                    },
                    sequence,
                },
            )
            .await?
            .required()?;
        if !response.resource.matches(scope, resource_ref) || response.sequence != sequence {
            return Err(Error::InvalidResponse);
        }
        Ok(response.receipt_ref)
    }
}

#[cfg(test)]
mod renewal_identity_tests {
    use super::*;

    #[test]
    fn empty_renewal_queue_requires_explicit_null_and_matching_identity() {
        let scope = Scope { store: 1, payer: 2 };
        let resource = "site:original";
        let mut reply = serde_json::json!({ "store": 1, "payer": 2, "resourceRef": resource });
        assert!(serde_json::from_value::<ScopedRenewalEvent>(reply.clone()).is_err());
        assert!(serde_json::from_str::<ScopedRenewalEvent>("null").is_err());
        reply["event"] = serde_json::Value::Null;
        let queue: ScopedRenewalEvent = serde_json::from_value(reply).unwrap();
        assert!(queue.event.is_none());
        assert!(queue.resource.matches(scope, resource));
        assert!(!queue.resource.matches(scope, "site:other"));
        assert!(
            !queue
                .resource
                .matches(Scope { store: 1, payer: 3 }, resource)
        );
    }

    #[test]
    fn renewal_receipt_requires_the_sequence_and_a_receipt_field() {
        let mut reply = serde_json::json!({
            "store": 1, "payer": 2, "resourceRef": "site:original", "sequence": 1,
        });
        assert!(serde_json::from_value::<ScopedRenewalReceipt>(reply.clone()).is_err());
        reply["receiptRef"] = serde_json::Value::Null;
        assert!(
            serde_json::from_value::<ScopedRenewalReceipt>(reply.clone())
                .unwrap()
                .receipt_ref
                .is_none()
        );
        reply.as_object_mut().unwrap().remove("sequence");
        assert!(serde_json::from_value::<ScopedRenewalReceipt>(reply).is_err());
    }
}
