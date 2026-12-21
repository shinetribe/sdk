use super::*;
use crate::private_operator::accepted;
use crate::tests::response;
use crate::{MarketSellerEnrollment, MarketSellerEnrollmentStatus, Response};
use reqwest::StatusCode;
use serde_json::{Value, to_value};

const FIXTURES: &str =
    include_str!("../../../../../test/conformance/commerce-catalog-operator.json");

#[test]
fn offer_proposal_readback_keeps_exact_terms_and_author() {
    let cases: Value = serde_json::from_str(FIXTURES).unwrap();
    let scope = OfferProposalScope {
        store: 1,
        item: 4,
        revision: 3,
    };
    assert_eq!(to_value(scope).unwrap(), cases["offerProposal"]["request"]);
    assert_eq!(
        to_value(scope).unwrap(),
        cases["offerProposalStatus"]["request"]
    );
    let status: OfferProposalStatus = response(&cases["offerProposalStatus"]).required().unwrap();
    assert_eq!(status.state, OfferProposalState::Declined);
    let read = |scenario: &str| {
        response(&cases[scenario]).optional::<OfferProposalReview>(Some("proposal_not_found"))
    };
    assert_eq!(
        read("offerProposal").unwrap(),
        Some(OfferProposalReview {
            terms: OfferProposalTerms {
                item: 4,
                seller: 2,
                revision: 3,
                unit_price_minor: 800,
                return_window_seconds: 3600,
            },
            author: OfferProposalAuthor {
                subject: 3,
                installation: 5,
                attachment_revision: 7,
                policy_version: 2,
            },
            confirmation_limit_seconds: Some(10),
        }),
    );
    assert_eq!(read("missingProposal").unwrap(), None);
    let query = PendingOfferProposalQuery {
        store: 1,
        seller: 2,
        after_item: 0,
    };
    let pending = &cases["pendingProposals"];
    assert_eq!(to_value(query).unwrap(), pending["request"]);
    let page: PendingOfferProposalPage = response(pending).required().unwrap();
    assert_eq!(
        page.proposals,
        vec![read("offerProposal").unwrap().unwrap()]
    );
    assert_eq!(page.next_after_item, None);
    assert!(matches!(
        read("denied"),
        Err(Error::Service {
            status: StatusCode::FORBIDDEN,
            ..
        })
    ));
}

#[test]
fn seller_enrollment_and_item_assignment_match_the_operator_contract() {
    let cases: Value = serde_json::from_str(FIXTURES).unwrap();
    let enrollment = MarketSellerEnrollment {
        store: 1,
        seller: 23,
        approval: "review:orchard-23",
    };
    let assignment = MarketItemAssignment {
        store: 1,
        item: 4,
        seller: 23,
    };
    assert_eq!(
        to_value(enrollment).unwrap(),
        cases["enrollSeller"]["request"]
    );
    assert_eq!(
        to_value(assignment).unwrap(),
        cases["assignItem"]["request"]
    );
    accepted(response(&cases["enrollSeller"])).unwrap();
    accepted(response(&cases["assignItem"])).unwrap();
    let decline = MarketOfferDecline {
        store: 1,
        terms: &OfferProposalTerms {
            item: 4,
            seller: 23,
            revision: 1,
            unit_price_minor: 601,
            return_window_seconds: 3600,
        },
    };
    assert_eq!(to_value(decline).unwrap(), cases["declineOffer"]["request"]);
    accepted(response(&cases["declineOffer"])).unwrap();
    assert_eq!(
        to_value(MarketItemScope { store: 1, item: 4 }).unwrap(),
        cases["itemAssignment"]["request"],
    );
    let item_status = |scenario: &str| {
        response(&cases[scenario])
            .optional::<MarketItemAssignmentStatus>(Some("assignment_not_found"))
    };
    assert_eq!(
        item_status("itemAssignment").unwrap(),
        Some(MarketItemAssignmentStatus { seller: 23 })
    );
    assert_eq!(item_status("missingAssignment").unwrap(), None);
    assert!(matches!(
        item_status("denied"),
        Err(Error::Service {
            status: StatusCode::FORBIDDEN,
            ..
        })
    ));
    let enrollment_status = |scenario: &str| {
        response(&cases[scenario])
            .optional::<MarketSellerEnrollmentStatus>(Some("seller_enrollment_not_found"))
    };
    assert_eq!(
        enrollment_status("sellerEnrollment").unwrap(),
        Some(MarketSellerEnrollmentStatus {
            approval: "review:orchard-23".to_owned(),
        }),
    );
    assert_eq!(enrollment_status("missingEnrollment").unwrap(), None);
    assert!(matches!(
        enrollment_status("missingSeller"),
        Err(Error::Service {
            status: StatusCode::NOT_FOUND,
            ..
        })
    ));
    assert!(matches!(
        accepted(response(&cases["conflictingEnrollment"])),
        Err(Error::Service {
            status: StatusCode::CONFLICT,
            ..
        })
    ));
}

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
