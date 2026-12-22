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

#[cfg(feature = "market-operator")]
#[test]
fn response_body_failure_preserves_an_error_status_but_cannot_confirm_success() {
    use std::{
        io::{BufRead, BufReader, Write},
        net::TcpListener,
        thread,
    };

    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let http = reqwest::Client::builder().no_proxy().build().unwrap();
    for (status, length, body) in [
        (
            429,
            MAX_RESPONSE_BYTES + 1,
            vec![b'x'; MAX_RESPONSE_BYTES + 1],
        ),
        (403, 64, b"truncated".to_vec()),
        (
            200,
            MAX_RESPONSE_BYTES + 1,
            vec![b'x'; MAX_RESPONSE_BYTES + 1],
        ),
        (200, 64, b"truncated".to_vec()),
    ] {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let worker = thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            stream
                .set_read_timeout(Some(Duration::from_secs(5)))
                .unwrap();
            let mut request = BufReader::new(&stream);
            let mut line = String::new();
            loop {
                line.clear();
                assert!(request.read_line(&mut line).unwrap() > 0);
                if line == "\r\n" {
                    break;
                }
            }
            write!(
                stream,
                "HTTP/1.1 {status} Fixture\r\nContent-Length: {length}\r\nConnection: close\r\n\r\n"
            )
            .unwrap();
            stream.write_all(&body).unwrap();
        });
        let result = runtime
            .block_on(send_request(http.get(format!("http://{address}"))))
            .and_then(Response::required::<Receipt>);
        worker.join().unwrap();
        match status {
            200 if length > MAX_RESPONSE_BYTES => {
                assert!(matches!(result, Err(Error::InvalidResponse)))
            }
            200 => assert!(matches!(result, Err(Error::Transport(_)))),
            _ => assert!(
                matches!(result, Err(Error::Service { status: actual, rejection_code: None })
                if actual.as_u16() == status)
            ),
        }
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
