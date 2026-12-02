//! `resources/routes/manifest.json` feeds the frontend's typed route helpers, so every entry must
//! match a route the application registers. Entries for areas not ported yet are allowed while
//! they're listed in `PENDING`, which shrinks to nothing as the rewrite lands...
use laravel::testing::prelude::*;
use serde_json::Value;

const PENDING: &[&str] = &[
    "invitations.decline",
    "invitations.accept",
    "mailer-connections.oauth.google.callback",
    "mailer-connections.oauth.microsoft.callback",
    "teams.index",
    "teams.store",
    "teams.edit",
    "teams.update",
    "teams.destroy",
    "teams.invitations.store",
    "teams.invitations.destroy",
    "teams.leave",
    "teams.members.update",
    "teams.members.destroy",
    "teams.switch",
    "tracking.click",
    "tracking.open",
    "unsubscribe.done",
    "unsubscribe.show",
    "unsubscribe.store",
    "campaigns.index",
    "campaigns.store",
    "campaigns.show",
    "campaigns.update",
    "campaigns.destroy",
    "campaigns.archive",
    "campaigns.duplicate",
    "campaigns.recipients.store",
    "campaigns.recipients.bulk-destroy",
    "campaigns.recipients.destroy",
    "campaigns.start",
    "campaigns.steps.store",
    "campaigns.steps.reorder",
    "campaigns.steps.update",
    "campaigns.steps.destroy",
    "campaigns.stop",
    "contact-fields.store",
    "contact-fields.update",
    "contact-fields.destroy",
    "contacts.index",
    "contacts.store",
    "contacts.imports.store",
    "contacts.show",
    "contacts.update",
    "contacts.destroy",
    "contacts.cell",
    "contacts.property",
    "folders.store",
    "folders.update",
    "folders.destroy",
    "lists.store",
    "lists.update",
    "lists.destroy",
    "lists.contacts.attach",
    "lists.contacts.detach",
    "mailer-connections.index",
    "mailer-connections.store",
    "mailer-connections.oauth.redirect",
    "mailer-connections.update",
    "mailer-connections.destroy",
    "mailer-connections.signature.update",
    "mailer-connections.verify",
    "placeholders.update",
    "placeholders.destroy",
    "signatures.index",
    "signatures.store",
    "signatures.update",
    "signatures.destroy",
    "templates.index",
    "templates.store",
    "templates.show",
    "templates.update",
    "templates.destroy",
    "placeholders.store",
];

#[laravel::test]
async fn every_manifest_route_is_registered(app: Application) {
    let manifest: Vec<Value> = serde_json::from_str(include_str!("../resources/routes/manifest.json")).unwrap();
    let listed = app.command("route:list --json").await;
    let listed = listed.assert_successful();
    let routes: Vec<Value> = serde_json::from_str(listed.output()).unwrap();

    let registered: Vec<(String, String)> = routes
        .iter()
        .flat_map(|route| {
            let uri = normalize(route["uri"].as_str().or(route["path"].as_str()).unwrap_or_default());
            methods(route).into_iter().map(move |method| (method, uri.clone()))
        })
        .collect();

    let missing: Vec<String> = manifest
        .iter()
        .filter(|entry| !PENDING.contains(&entry["name"].as_str().unwrap()))
        .filter_map(|entry| {
            let uri = normalize(entry["uri"].as_str().unwrap());
            let method = entry["methods"][0].as_str().unwrap().to_uppercase();

            (!registered.contains(&(method.clone(), uri.clone())))
                .then(|| format!("{} {method} {uri}", entry["name"].as_str().unwrap()))
        })
        .collect();

    assert!(
        missing.is_empty(),
        "manifest routes not registered:\n{}",
        missing.join("\n")
    );
}

fn methods(route: &Value) -> Vec<String> {
    match &route["method"] {
        Value::String(method) => method.split('|').map(str::to_uppercase).collect(),
        Value::Array(methods) => methods
            .iter()
            .filter_map(Value::as_str)
            .map(str::to_uppercase)
            .collect(),
        _ => match &route["methods"] {
            Value::Array(methods) => methods
                .iter()
                .filter_map(Value::as_str)
                .map(str::to_uppercase)
                .collect(),
            _ => Vec::new(),
        },
    }
}

/// `/{campaignEmail:tracker}` and `/{campaign_email}` both become `/{}`, since only the shape matters.
fn normalize(uri: &str) -> String {
    let mut out = String::new();
    let mut depth = 0;

    for character in format!("/{}", uri.trim_start_matches('/')).chars() {
        match character {
            '{' => {
                depth += 1;
                out.push_str("{}");
            }
            '}' => depth -= 1,
            _ if depth > 0 => {}
            _ => out.push(character),
        }
    }

    if out.len() > 1 {
        out.trim_end_matches('/').to_owned()
    } else {
        out
    }
}
