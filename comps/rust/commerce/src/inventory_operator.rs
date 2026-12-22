use crate::{Error, private_operator::PrivateOperator};
use serde::{Deserialize, Serialize};

const OPENING_STOCK: &str = "v1/inventory/opening-stock";

/// Initial quantity for a managed Inventory item. Repeat the exact terms on retry.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct OpeningStock {
    pub item: u8,
    pub quantity: u8,
}

/// A client for the private Inventory listener using its pinned operator identity.
#[derive(Clone)]
pub struct InventoryOperator(PrivateOperator);

impl InventoryOperator {
    pub fn new(origin: &str, root_pem: &[u8], identity_pem: &[u8]) -> Result<Self, Error> {
        Ok(Self(PrivateOperator::new(origin, root_pem, identity_pem)?))
    }

    /// Sets opening stock once. Commerce rejects conflicting terms on an existing item.
    pub async fn provision_opening_stock(&self, stock: OpeningStock) -> Result<(), Error> {
        self.0.submit(OPENING_STOCK, &stock).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{private_operator::accepted, tests::response};
    use reqwest::StatusCode;
    use serde_json::{Value, to_value};

    #[test]
    fn opening_stock_matches_the_operator_contract() {
        let cases: Value = serde_json::from_str(include_str!(
            "../../../../test/conformance/commerce-inventory-operator.json"
        ))
        .unwrap();
        let opening = &cases["openingStock"];
        assert_eq!(opening["path"], format!("/{OPENING_STOCK}"));
        assert_eq!(
            to_value(OpeningStock {
                item: 5,
                quantity: 2
            })
            .unwrap(),
            opening["request"]
        );
        accepted(response(opening)).unwrap();
        accepted(response(&cases["exactReplay"])).unwrap();
        assert!(matches!(
            accepted(response(&cases["conflictingOpening"])),
            Err(Error::Service {
                status: StatusCode::CONFLICT,
                ..
            })
        ));
        assert!(matches!(
            accepted(response(&cases["unavailable"])),
            Err(Error::Service {
                status: StatusCode::SERVICE_UNAVAILABLE,
                ..
            })
        ));
    }
}
