use super::*;
use crate::tests::{SCENARIOS, response};
use serde_json::{Value, to_value};

#[test]
fn market_orders_and_checkout_match_the_merchant_wire_contract() {
    let fixtures: Value = serde_json::from_str(SCENARIOS).unwrap();
    let market = &fixtures["market"];
    let scope = Scope { store: 1, payer: 1 };
    assert_eq!(
        to_value(StoreLookup { store: 1 }).unwrap(),
        market["session"]["request"]
    );
    assert_eq!(
        response(&market["session"])
            .required::<MarketSession>()
            .unwrap(),
        MarketSession {
            actor: 1,
            installation: 2,
            attachment_revision: 3
        }
    );
    assert_eq!(
        to_value(ListingsLookup {
            scope,
            after_item: 0
        })
        .unwrap(),
        market["listings"]["request"]
    );
    let listing = response(&market["listings"])
        .required::<MarketListings>()
        .unwrap();
    assert_eq!(listing.listings[0].unit_price_minor, 2000);
    assert_eq!(listing.next_after_item, None);

    let lines = [
        MarketCheckoutLine {
            item: 1,
            revision: 2,
            quantity: 1,
        },
        MarketCheckoutLine {
            item: 5,
            revision: 2,
            quantity: 1,
        },
    ];
    let reference = "market-order";
    assert_eq!(
        to_value(MarketCheckout {
            scope,
            attachment_revision: 3,
            reference,
            lines: &lines,
            amount_minor: 2600
        })
        .unwrap(),
        market["checkout"]["request"]
    );
    let receipt = response(&market["checkout"])
        .required::<MarketReceipt>()
        .unwrap();
    assert_eq!(receipt.amount_minor, 2600);
    assert_eq!(
        receipt
            .lines
            .iter()
            .map(|line| (line.seller, line.amount_minor, line.return_window_seconds))
            .collect::<Vec<_>>(),
        [(2, 2000, 86400), (3, 600, 3600)]
    );
    assert_eq!(
        to_value(MarketReceiptLookup {
            scope,
            attachment_revision: 3,
            reference
        })
        .unwrap(),
        market["missingReceipt"]["request"]
    );
    assert_eq!(
        response(&market["missingReceipt"])
            .optional::<MarketReceipt>(Some("market_receipt_missing"))
            .unwrap(),
        None
    );
    assert!(matches!(
        response(&fixtures["denied"]).decode::<MarketReceipt>(true),
        Err(Error::Service {
            status: reqwest::StatusCode::FORBIDDEN,
            ..
        })
    ));

    assert_eq!(
        to_value(OrdersLookup { scope, before: 42 }).unwrap(),
        market["orders"]["request"]
    );
    let orders = response(&market["orders"])
        .required::<MarketOrders>()
        .unwrap();
    assert_eq!(
        orders.orders[0],
        MarketOrder {
            reference: reference.into(),
            paid_at: 1000,
            amount_minor: 2600
        }
    );
    assert_eq!(orders.next_before, Some(40));
}
