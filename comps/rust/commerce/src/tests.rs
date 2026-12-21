use super::*;
use serde_json::{Value, json};

pub(super) const SCENARIOS: &str =
    include_str!("../../../../test/conformance/commerce-merchant.json");

pub(super) fn response(fixture: &Value) -> Response {
    Response {
        status: StatusCode::from_u16(fixture["status"].as_u64().unwrap() as u16).unwrap(),
        body: serde_json::to_vec(&fixture["response"]).unwrap(),
    }
}

#[test]
fn supplied_tls_roots_cannot_be_silently_ignored() {
    for invalid in [
        b"".as_slice(),
        b"not a certificate",
        b"-----BEGIN CERTIFICATE-----\n",
    ] {
        assert!(matches!(
            Client::with_tls_root("https://commerce.example", Some(invalid)),
            Err(Error::InvalidTlsRoot)
        ));
        assert!(matches!(
            CatalogOperator::new("https://catalog.example", invalid, b""),
            Err(Error::InvalidTlsRoot)
        ));
    }
}

#[test]
fn checkout_and_billing_match_merchant_wire_contract() {
    let fixtures: Value = serde_json::from_str(SCENARIOS).unwrap();
    let scope = Scope { store: 1, payer: 1 };
    let application = &fixtures["applicationPurchase"];
    let review = response(application)
        .required::<ApplicationPurchaseReview>()
        .unwrap();
    assert_eq!(review.state, ApplicationPurchaseState::Payable);
    assert!(!review.fulfilled);
    let mut fulfilled = application.clone();
    fulfilled["response"]["state"] = json!("paid");
    fulfilled["response"]["fulfilled"] = json!(true);
    let completed = response(&fulfilled)
        .required::<ApplicationPurchaseReview>()
        .unwrap();
    assert_eq!(completed.state, ApplicationPurchaseState::Paid);
    assert!(completed.fulfilled);
    assert_eq!(
        serde_json::to_value(ApplicationPurchase {
            scope,
            reference: "site-purchase",
            terms: &review.terms,
        })
        .unwrap(),
        application["request"]
    );
    let request = Checkout {
        scope,
        reference: "checkout-123",
        item: 1,
        revision: 1,
        quantity: 1,
    };
    assert_eq!(
        serde_json::to_value(&request).unwrap(),
        fixtures["checkout"]["request"]
    );
    assert_eq!(
        response(&fixtures["checkout"])
            .required::<Receipt>()
            .unwrap(),
        Receipt { amount_minor: 2000 }
    );
    assert_eq!(
        serde_json::to_value(scope).unwrap(),
        fixtures["balance"]["request"]
    );
    assert_eq!(
        response(&fixtures["balance"])
            .required::<Balance>()
            .unwrap(),
        Balance {
            available_minor: 1000
        }
    );
    assert_eq!(
        serde_json::to_value(StoreLookup { store: 1 }).unwrap(),
        fixtures["billingSession"]["request"]
    );
    assert_eq!(
        response(&fixtures["billingSession"])
            .required::<BillingSession>()
            .unwrap(),
        BillingSession {
            actor: 1,
            installation: 2,
            attachment_revision: 3,
            payer: 4,
            payer_binding_revision: None,
        }
    );
    assert_eq!(
        serde_json::to_value(ReceiptLookup {
            scope,
            reference: request.reference,
        })
        .unwrap(),
        fixtures["missingReceipt"]["request"]
    );
    assert_eq!(
        response(&fixtures["missingReceipt"])
            .decode::<Receipt>(true)
            .unwrap(),
        None
    );
    for (case, status, code) in [
        ("missingRoute", StatusCode::NOT_FOUND, None),
        ("denied", StatusCode::FORBIDDEN, None),
        ("rejected", StatusCode::CONFLICT, Some(7)),
        ("uncertain", StatusCode::SERVICE_UNAVAILABLE, None),
    ] {
        assert!(matches!(
            response(&fixtures[case]).decode::<Receipt>(true),
            Err(Error::Service { status: actual, rejection_code })
                if actual == status && rejection_code == code
        ));
    }
    assert!(matches!(
        response(&json!({"status": 200, "response": {"amountMinor": -1}})).required::<Receipt>(),
        Err(Error::InvalidResponse)
    ));
}

#[test]
fn merchant_client_requires_an_https_origin() {
    assert!(Client::new("https://merchant.example").is_ok());
    for bad in [
        "http://merchant.example",
        "https://user:password@merchant.example",
        "https://merchant.example/path",
        "https://merchant.example/?q=1",
        "https://merchant.example/#token",
    ] {
        assert!(matches!(Client::new(bad), Err(Error::InvalidOrigin)));
    }
}
