use std::collections::HashMap;

use base64::prelude::*;

use crate::api::live::utils;
use crate::models::soap;

pub struct RSTRequest<'a> {
    pub signed_xml: String,
    pub signature: Option<super::RSTSignature<'a>>,
}

impl<'a> RSTRequest<'a> {
    /// Makes a POST request with `reqwest::Client` and decrypts the envelope if applicable
    pub async fn request(
        self,
        client: &reqwest::Client,
    ) -> Result<soap::Envelope, super::RSTError> {
        tracing::trace!("Making RST2.srf request");
        let response = client
        .post("https://login.live.com/RST2.srf")
        .header("User-Agent", "MSAWindows/55 (OS 10.0.26100.0.0 ge_release; IDK 10.0.26100.5074 ge_release; Cfg 16.000.29325.00; Test 0)")
        .header("Content-Type", "application/soap+xml")
        .header("Host", "login.live.com")
        .body(self.signed_xml)
        .send()
        .await?;

        let response_text = response.text().await?;
        // A login.live.com responde FALHA no mesmo envelope, sem os campos do token: sem
        // isto o erro era só "missing field TokenType", e o motivo (o código do psf) se perdia.
        let envelope: soap::Envelope = match quick_xml::de::from_str(&response_text) {
            Ok(envelope) => envelope,
            Err(error) => match fault_reason(&response_text) {
                Some(reason) => return Err(super::RSTError::UnexpectedBody(reason)),
                None => return Err(error.into()),
            },
        };

        verify_and_decrypt_envelope(self.signature, response_text, envelope)
    }
}

/// The reason in a SOAP fault from login.live.com (`psf:code`, `psf:text`, `S:Text`),
/// without anything else from the body. `None` when the body is not a fault.
fn fault_reason(body: &str) -> Option<String> {
    if !body.contains("Fault") && !body.contains("psf:pp") {
        return None;
    }
    let tag = |name: &str| -> Option<String> {
        let start = body.find(&format!("<{name}"))?;
        let open_end = start + body[start..].find('>')? + 1;
        let close = open_end + body[open_end..].find(&format!("</{name}>"))?;
        Some(body[open_end..close].trim().chars().take(160).collect())
    };
    let parts: Vec<String> = ["psf:reqstatus", "psf:code", "psf:text", "S:Value", "S:Text", "faultstring"]
        .iter().filter_map(|n| tag(n).filter(|t| !t.is_empty()).map(|t| format!("{n}={t}"))).collect();
    Some(if parts.is_empty() { "SOAP fault without a reason".to_owned() } else { parts.join(" ") })
}

fn verify_and_decrypt_envelope<'a>(
    signature: Option<super::RSTSignature<'a>>,
    xml_text: String,
    mut envelope: soap::Envelope,
) -> Result<soap::Envelope, super::RSTError> {
    let Some(signature) = signature else {
        tracing::debug!("No signature, returning raw envelope");
        return Ok(envelope);
    };
    tracing::trace!("Decrypting soap::Envelope");
    let nonces: HashMap<String, String> = envelope
        .header
        .security
        .derived_key_tokens
        .iter()
        .map(|token| (token.id.clone(), token.nonce.clone()))
        .collect();

    if let Some(security_signature) = &envelope.header.security.signature
        && let Some(key_info) = &security_signature.key_info
    {
        let id = &key_info.security_token_reference.reference.uri;
        let nonce = nonces.get(&id[1..]).ok_or(super::RSTError::MissingNonce)?;
        let nonce = BASE64_STANDARD.decode(nonce)?;
        let key = signature.signing_key(&nonce)?;
        let mut kmgr = bergshamra::KeysManager::new();
        kmgr.add_key(bergshamra::Key::new(key, bergshamra::KeyUsage::Verify));
        let ctx = bergshamra::DsigContext::new(kmgr).with_strict_verification(false);
        let result = bergshamra::verify(&ctx, &xml_text)?;
        match result {
            bergshamra::VerifyResult::Invalid { reason } => {
                return Err(super::RSTError::InvalidResponseSignature(reason));
            }
            bergshamra::VerifyResult::Valid { .. } => tracing::debug!("Verification successful"),
        }
    }

    if envelope.header.pp.is_none()
        && let Some(enc_pp) = envelope.header.encrypted_pp.take()
    {
        tracing::trace!("Decrypting soap::PP");
        let pp = utils::decrypt_soap_encrypted_data(
            Box::new(enc_pp.encrypted_data),
            &signature,
            &nonces,
        )?;
        envelope.header.pp = pp;
    }

    if let soap::BodyContent::EncryptedData(enc_data) = envelope.body.body {
        tracing::trace!("Decrypting soap::Body");
        envelope.body.body = utils::decrypt_soap_encrypted_data(enc_data, &signature, &nonces)?;
    }

    Ok(envelope)
}
