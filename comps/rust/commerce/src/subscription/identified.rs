use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::Value;

use super::{
    AcceptedPlanChange, ApplicationGeneration, ApplicationGenerationChange, ApplicationLookup,
    ApplicationPlanChange, ApplicationPlanChangeQuote, ApplicationPlanSelection,
    ApplicationReenrollment, ApplicationReenrollmentQuote, ApplicationSubscription,
    ApplicationSubscriptionAccess, ApplicationSubscriptionReview, BoundConsent, Cancellation,
    Client, Error, Scope, SubscriptionPeriod,
};

#[derive(Deserialize)]
#[serde(bound(deserialize = "T: Deserialize<'de>"))]
struct IdentifiedReply<T> {
    request: Value,
    #[serde(deserialize_with = "Deserialize::deserialize")]
    result: T,
}

impl Client {
    async fn identified_application_subscription<T: DeserializeOwned>(
        &self,
        path: &str,
        session: &str,
        request: &impl Serialize,
    ) -> Result<T, Error> {
        let request = serde_json::to_value(request).map_err(|_| Error::InvalidResponse)?;
        let reply: IdentifiedReply<T> = self.send(path, session, &request).await?.required()?;
        if reply.request != request {
            return Err(Error::InvalidResponse);
        }
        Ok(reply.result)
    }

    pub async fn review_application_subscription_with_identity(
        &self,
        session: &str,
        scope: Scope,
        resource_ref: &str,
    ) -> Result<ApplicationSubscriptionReview, Error> {
        self.identified_application_subscription(
            "v1/application-subscriptions/review-with-identity",
            session,
            &ApplicationLookup {
                scope,
                resource_ref,
            },
        )
        .await
    }

    /// Read access for the exact scope and Site, including an identified absent subscription.
    pub async fn application_subscription_access_with_identity(
        &self,
        session: &str,
        scope: Scope,
        resource_ref: &str,
    ) -> Result<Option<ApplicationSubscriptionAccess>, Error> {
        self.identified_application_subscription(
            "v1/application-subscriptions/access-with-identity",
            session,
            &ApplicationLookup {
                scope,
                resource_ref,
            },
        )
        .await
    }

    pub async fn quote_application_plan_change_with_identity(
        &self,
        session: &str,
        selection: &ApplicationPlanSelection<'_>,
    ) -> Result<ApplicationPlanChangeQuote, Error> {
        self.identified_application_subscription(
            "v1/application-subscriptions/quote-plan-change-with-identity",
            session,
            selection,
        )
        .await
    }

    pub async fn quote_application_reenrollment_with_identity(
        &self,
        session: &str,
        selection: &ApplicationPlanSelection<'_>,
    ) -> Result<ApplicationReenrollmentQuote, Error> {
        self.identified_application_subscription(
            "v1/application-subscriptions/quote-reenrollment-with-identity",
            session,
            selection,
        )
        .await
    }

    pub async fn enroll_application_subscription_with_receipt(
        &self,
        session: &str,
        request: &ApplicationSubscription<'_>,
        payer_binding_revision: u32,
    ) -> Result<SubscriptionPeriod, Error> {
        let period: SubscriptionPeriod = self
            .identified_application_subscription(
                "v1/application-subscriptions/enroll-with-receipt",
                session,
                &BoundConsent {
                    terms: request,
                    payer_binding_revision,
                },
            )
            .await?;
        period.check_terms(request.selection.revision, request.amount_minor)
    }

    pub async fn cancel_application_generation_with_receipt(
        &self,
        session: &str,
        scope: Scope,
        resource_ref: &str,
        generation: u32,
    ) -> Result<u64, Error> {
        let cancellation: Cancellation = self
            .identified_application_subscription(
                "v1/application-subscriptions/cancel-with-receipt",
                session,
                &ApplicationGeneration {
                    resource: ApplicationLookup {
                        scope,
                        resource_ref,
                    },
                    generation,
                },
            )
            .await?;
        Ok(cancellation.paid_through)
    }

    pub async fn accept_application_generation_plan_change_with_receipt(
        &self,
        session: &str,
        change: &ApplicationPlanChange<'_>,
        generation: u32,
        payer_binding_revision: u32,
    ) -> Result<u32, Error> {
        let accepted: AcceptedPlanChange = self
            .identified_application_subscription(
                "v1/application-subscriptions/accept-plan-change-with-receipt",
                session,
                &BoundConsent {
                    terms: ApplicationGenerationChange { change, generation },
                    payer_binding_revision,
                },
            )
            .await?;
        accepted.check_version(change.expected_version)
    }

    pub async fn reenroll_application_subscription_with_receipt(
        &self,
        session: &str,
        request: &ApplicationReenrollment<'_>,
        payer_binding_revision: u32,
    ) -> Result<SubscriptionPeriod, Error> {
        let period: SubscriptionPeriod = self
            .identified_application_subscription(
                "v1/application-subscriptions/reenroll-with-receipt",
                session,
                &BoundConsent {
                    terms: request,
                    payer_binding_revision,
                },
            )
            .await?;
        period.check_terms(request.selection.revision, request.amount_minor)
    }
}
