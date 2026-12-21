use super::*;
use crate::tests::response;
use reqwest::StatusCode;
use serde_json::{Value, to_value};

const FIXTURES: &str =
    include_str!("../../../../../test/conformance/commerce-catalog-operator.json");

#[test]
fn reviewed_seller_and_offer_revisions_match_the_catalog_contract() {
    let cases: Value = serde_json::from_str(FIXTURES).unwrap();
    let seller = MarketSellerScope {
        store: 1,
        installation: 5,
        seller: 2,
    };
    let offer = MarketOfferScope {
        store: 1,
        installation: 5,
        item: 4,
    };
    let registration = MarketSellerRegistration {
        scope: seller,
        attachment_revision: 7,
        version: 3,
        enabled: true,
    };
    let approval = MarketOfferApproval {
        scope: offer,
        attachment_revision: 7,
        seller_version: 3,
        seller: 2,
        revision: 9,
        unit_price_minor: 700,
        return_window_seconds: 3600,
        version: 1,
    };
    assert_eq!(
        to_value(registration).unwrap(),
        cases["setSeller"]["request"]
    );
    assert_eq!(
        to_value(approval).unwrap(),
        cases["approveOffer"]["request"]
    );
    assert_eq!(to_value(seller).unwrap(), cases["sellerStatus"]["request"]);
    assert_eq!(to_value(offer).unwrap(), cases["offerStatus"]["request"]);
    accepted(response(&cases["setSeller"])).unwrap();
    accepted(response(&cases["approveOffer"])).unwrap();

    assert_eq!(
        response(&cases["sellerStatus"])
            .optional::<MarketSellerRegistrationStatus>(Some("registration_not_found"))
            .unwrap(),
        Some(MarketSellerRegistrationStatus {
            version: 3,
            attachment_revision: 7,
            enabled: true,
            current_attachment_revision: None,
        }),
    );
    assert_eq!(
        response(&cases["offerStatus"])
            .optional::<MarketOfferApprovalStatus>(Some("approval_not_found"))
            .unwrap(),
        Some(MarketOfferApprovalStatus {
            version: 1,
            attachment_revision: 7,
            seller_version: 3,
            offer_revision: 9,
            seller: 2,
            unit_price_minor: 700,
            return_window_seconds: 3600,
            visible: false,
            current_attachment_revision: Some(8),
        }),
    );
}

#[test]
fn readback_distinguishes_absence_from_denial_and_uncertainty() {
    let cases: Value = serde_json::from_str(FIXTURES).unwrap();
    assert_eq!(
        response(&cases["missingSeller"])
            .optional::<MarketSellerRegistrationStatus>(Some("registration_not_found"))
            .unwrap(),
        None,
    );
    assert_eq!(
        response(&cases["missingOffer"])
            .optional::<MarketOfferApprovalStatus>(Some("approval_not_found"))
            .unwrap(),
        None,
    );
    for (scenario, expected) in [
        ("missingOffer", StatusCode::NOT_FOUND),
        ("denied", StatusCode::FORBIDDEN),
        ("stale", StatusCode::CONFLICT),
        ("uncertain", StatusCode::SERVICE_UNAVAILABLE),
    ] {
        assert!(matches!(
            response(&cases[scenario]).optional::<MarketSellerRegistrationStatus>(Some("registration_not_found")),
            Err(Error::Service { status, .. }) if status == expected
        ));
    }
    assert!(matches!(
        accepted(Response {
            status: StatusCode::OK,
            body: br#"{"accepted":false}"#.to_vec(),
        }),
        Err(Error::InvalidResponse),
    ));
}
