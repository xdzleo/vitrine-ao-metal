//! Standalone diagnostics; only the signing bridge regression runs in tests.
#[cfg(not(test))]
mod models {
    pub use ::xodus::models::*;
}
#[cfg(not(test))]
#[path = "demetrios_probe_runtime/mod.rs"]
mod diagnostic;
#[cfg(not(test))]
fn main() {
    diagnostic::main();
}

#[cfg(test)]
mod signing_bridge_tests {
    use xodus::xal::{
        RequestSigner, RequestVerification, SignaturePolicyCache, extensions::SigningReqwestBuilder,
    };
    #[tokio::test]
    async fn probe_signing_bridge_preserves_signed_headers_body_and_verification() {
        // Seed policy locally: this regression test must make no network calls.
        let endpoints=serde_json::from_value(serde_json::json!({
            "EndPoints":[{"Protocol":"https","Host":"licensing.mp.microsoft.com","HostType":"fqdn",
                "RelyingParty":"http://licensing.xboxlive.com","TokenType":"JWT","SignaturePolicyIndex":0}],
            "SignaturePolicies":[{"Version":1,"SupportedAlgorithms":["ES256"],"MaxBodyBytes":8192,"SupportedSignatureTypes":["XBL"]}]
        })).unwrap();
        let mut signer = RequestSigner::default();
        signer.signature_policy_cache = SignaturePolicyCache::new(endpoints);
        let endpoint = "https://licensing.mp.microsoft.com/v7.0/licenses/content";
        let bytes = br#"{"synthetic":"probe-content"}"#.to_vec();
        let signed = reqwest_legacy::Client::new()
            .post(endpoint)
            .header("Authorization", "XBL3.0 x=synthetic;placeholder")
            .header("Content-Type", "application/json")
            .body(bytes.clone())
            .sign(&mut signer, None)
            .await
            .unwrap()
            .build()
            .unwrap();
        assert!(signed.headers().contains_key("Signature"));
        signer.verify(signed.try_clone().unwrap()).await.unwrap();
        let mut bridge = reqwest::Client::new().post(endpoint);
        for (name, value) in signed.headers() {
            bridge = bridge.header(name.as_str(), value.as_bytes());
        }
        let bridge = bridge
            .body(signed.body().unwrap().as_bytes().unwrap().to_vec())
            .build()
            .unwrap();
        for header in ["Signature", "Authorization", "Content-Type"] {
            assert_eq!(
                bridge.headers()[header].as_bytes(),
                signed.headers()[header].as_bytes()
            );
        }
        assert_eq!(bridge.method().as_str(), signed.method().as_str());
        assert_eq!(bridge.url().as_str(), signed.url().as_str());
        assert_eq!(bridge.body().unwrap().as_bytes().unwrap(), bytes);
    }
}
