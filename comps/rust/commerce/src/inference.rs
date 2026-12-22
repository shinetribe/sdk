use serde::{Deserialize, Serialize};

use super::{Client, Error, Scope};

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InferenceRoute {
    pub route: u32,
    pub route_revision: u32,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InferenceEnvelope {
    #[serde(flatten)]
    pub route: InferenceRoute,
    pub max_input: u64,
    pub max_output: u64,
}

#[derive(Clone, Copy, Debug, Serialize)]
pub struct InferenceReservation<'a> {
    #[serde(flatten)]
    pub scope: Scope,
    pub reference: &'a str,
}

#[derive(Clone, Copy, Debug, Serialize)]
pub struct InferenceAdmission<'a> {
    #[serde(flatten)]
    pub reservation: InferenceReservation<'a>,
    pub resource: u32,
    #[serde(flatten)]
    pub envelope: InferenceEnvelope,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct InferenceHold {
    pub rate_revision: u32,
    pub reserved_minor: u64,
}

#[derive(Clone, Copy, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InferenceFinish<'a> {
    #[serde(flatten)]
    pub reservation: InferenceReservation<'a>,
    pub provider_event: &'a str,
    pub input: u64,
    pub output: u64,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct InferenceInvoice {
    pub rate_revision: u32,
    pub amount_minor: u64,
    pub input: u64,
    pub output: u64,
    pub excess_input: u64,
    pub excess_output: u64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct InferenceReceipt {
    #[serde(flatten)]
    scope: Scope,
    reference: String,
    provider_event: String,
    #[serde(flatten)]
    invoice: InferenceInvoice,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq)]
#[serde(rename_all = "kebab-case")]
pub enum InferencePhase {
    AwaitingClaim,
    Claimed,
    OutcomeRecorded,
    Cancelled,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq)]
pub struct InferenceUsage {
    pub input: u64,
    pub output: u64,
    pub terminal: bool,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq)]
pub struct InferenceState {
    pub phase: InferencePhase,
    pub envelope: InferenceEnvelope,
    pub observation: InferenceUsage,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum Dispatch {
    Permitted(InferenceEnvelope),
    Unavailable(()),
}

#[derive(Deserialize)]
struct ClaimOutcome {
    dispatch: Dispatch,
}

impl Client {
    pub async fn admit_inference(
        &self,
        session: &str,
        admission: &InferenceAdmission<'_>,
    ) -> Result<InferenceHold, Error> {
        self.send("v1/inference/admit", session, admission)
            .await?
            .required()
    }

    /// Only a returned envelope permits dispatch. A replay of a committed claim returns `None`.
    pub async fn claim_inference(
        &self,
        session: &str,
        reservation: InferenceReservation<'_>,
        route: InferenceRoute,
    ) -> Result<Option<InferenceEnvelope>, Error> {
        #[derive(Serialize)]
        struct Claim<'a> {
            #[serde(flatten)]
            reservation: InferenceReservation<'a>,
            #[serde(flatten)]
            route: InferenceRoute,
        }
        let outcome = self
            .send("v1/inference/claim", session, &Claim { reservation, route })
            .await?
            .required::<ClaimOutcome>()?;
        Ok(match outcome.dispatch {
            Dispatch::Permitted(envelope) => Some(envelope),
            Dispatch::Unavailable(()) => None,
        })
    }

    pub async fn inference_state(
        &self,
        session: &str,
        reservation: &InferenceReservation<'_>,
    ) -> Result<Option<InferenceState>, Error> {
        self.send("v1/inference/state", session, reservation)
            .await?
            .optional(Some("inference_missing"))
    }

    pub async fn finish_inference(
        &self,
        session: &str,
        usage: &InferenceFinish<'_>,
    ) -> Result<InferenceInvoice, Error> {
        self.send("v1/inference/finish", session, usage)
            .await?
            .required()
    }

    /// Finish or replay settlement and require a receipt for this attempt and provider event.
    pub async fn finish_inference_with_receipt(
        &self,
        session: &str,
        usage: &InferenceFinish<'_>,
    ) -> Result<InferenceInvoice, Error> {
        let receipt: InferenceReceipt = self
            .send("v1/inference/finish-with-receipt", session, usage)
            .await?
            .required()?;
        if receipt.scope != usage.reservation.scope
            || receipt.reference != usage.reservation.reference
            || receipt.provider_event != usage.provider_event
        {
            return Err(Error::InvalidResponse);
        }
        Ok(receipt.invoice)
    }

    pub async fn cancel_unclaimed_inference(
        &self,
        session: &str,
        reservation: &InferenceReservation<'_>,
    ) -> Result<InferenceInvoice, Error> {
        self.send("v1/inference/cancel", session, reservation)
            .await?
            .required()
    }
}

#[cfg(test)]
mod tests {
    use super::{ClaimOutcome, Dispatch};

    #[test]
    fn dispatch_requires_an_explicit_claim_result() {
        assert!(serde_json::from_str::<ClaimOutcome>("{}").is_err());
        assert!(serde_json::from_str::<ClaimOutcome>(r#"{"dispatch":false}"#).is_err());
        assert!(matches!(
            serde_json::from_str::<ClaimOutcome>(r#"{"dispatch":null}"#)
                .unwrap()
                .dispatch,
            Dispatch::Unavailable(())
        ));
        let granted = serde_json::from_str::<ClaimOutcome>(
            r#"{"dispatch":{"route":7,"routeRevision":3,"maxInput":20,"maxOutput":10}}"#,
        )
        .unwrap();
        assert!(matches!(granted.dispatch, Dispatch::Permitted(envelope)
            if envelope.route.route_revision == 3 && envelope.max_output == 10));
    }
}
