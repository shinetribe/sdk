use crate::{Error, Response, add_tls_roots, http_builder, https_origin, send_request};
use reqwest::{Identity, Url};
use serde::{Deserialize, Serialize};

#[derive(Clone)]
pub(crate) struct PrivateOperator {
    origin: Url,
    http: reqwest::Client,
}

impl PrivateOperator {
    pub(crate) fn new(origin: &str, root_pem: &[u8], identity_pem: &[u8]) -> Result<Self, Error> {
        let origin = https_origin(origin)?;
        let http = add_tls_roots(
            http_builder().no_proxy().tls_built_in_root_certs(false),
            root_pem,
        )?;
        let identity = Identity::from_pem(identity_pem).map_err(Error::Transport)?;
        let http = http.identity(identity).build().map_err(Error::Transport)?;
        Ok(Self { origin, http })
    }

    pub(crate) async fn post(&self, path: &str, body: &impl Serialize) -> Result<Response, Error> {
        let endpoint = self.origin.join(path).map_err(|_| Error::InvalidOrigin)?;
        send_request(self.http.post(endpoint).json(body)).await
    }

    pub(crate) async fn submit(&self, path: &str, body: &impl Serialize) -> Result<(), Error> {
        accepted(self.post(path, body).await?)
    }
}

pub(crate) fn accepted(response: Response) -> Result<(), Error> {
    #[derive(Deserialize)]
    struct Acknowledgment {
        accepted: bool,
    }
    if response.required::<Acknowledgment>()?.accepted {
        Ok(())
    } else {
        Err(Error::InvalidResponse)
    }
}
