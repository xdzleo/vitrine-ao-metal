//! Vitrine: the package files Microsoft serves for one content id, as JSON, without
//! downloading. Used for the older EAPPX/EAPPXBUNDLE packages, which the Store plan
//! marks unsupported but whose files the same package service may still describe.
use std::process::ExitCode;

use xodus::tokens::TokenManager;

use crate::package::get_packages;

pub async fn run(client: &reqwest::Client, tokens: &TokenManager, content_id: String) -> ExitCode {
    match get_packages(client, tokens, content_id).await {
        Ok(package) => {
            let files: Vec<_> = package.package_files.iter().map(|f| serde_json::json!({
                "fileName": f.file_name,
                "fileSize": f.file_size,
                "urls": f.cdn_root_paths.iter().map(|root| format!("{root}{}", f.relative_url)).collect::<Vec<_>>(),
                "licenseUsageType": f.license_usage_type,
                "hasKeyBlob": !f.key_blob.is_empty(),
            })).collect();
            println!("{}", serde_json::json!({ "contentId": package.content_id, "version": package.version, "files": files }));
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}
