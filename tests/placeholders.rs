mod support;

use app::models::{
    Campaign, Contact, ContactField, ContactIdentity, ContactIdentityType, ContactProperty, MailerConnection,
    MailerType, Recipient, Signature, Team,
};
use app::services::mail::PlaceholderRenderer;
use app::support::merge_fields::{self, MergeField};
use laravel::model::create;
use laravel::testing::prelude::*;

async fn recipient_for(team: &Team, name: &str) -> laravel::Result<(Contact, Recipient)> {
    let contact = create!(Contact { team_id: team.id, name }).await?;
    let campaign = create!(Campaign {
        team_id: team.id,
        name: "Campaign",
        timezone: "UTC"
    })
    .await?;
    let recipient = create!(Recipient {
        campaign_id: campaign.id,
        contact_id: contact.id
    })
    .await?;

    Ok((contact, recipient))
}

async fn identity(team: &Team, contact: &Contact, kind: ContactIdentityType, value: &str) -> laravel::Result<()> {
    create!(ContactIdentity {
        team_id: team.id,
        contact_id: contact.id,
        identity_type: kind,
        normalized_value: value,
    })
    .await?;

    Ok(())
}

async fn field(team: &Team, contact: &Contact, name: &str, value: &str) -> laravel::Result<()> {
    let field = create!(ContactField { team_id: team.id, name }).await?;

    create!(ContactProperty {
        contact_id: contact.id,
        contact_field_id: field.id,
        value: Some(value.to_owned()),
    })
    .await?;

    Ok(())
}

async fn signature(team: &Team, body: &str, is_default: bool) -> laravel::Result<Signature> {
    create!(Signature {
        team_id: team.id,
        name: "Signature",
        body,
        is_default,
    })
    .await
}

async fn connection(team: &Team, signature: Option<&Signature>) -> laravel::Result<MailerConnection> {
    create!(MailerConnection {
        team_id: team.id,
        name: "Connection",
        mailer_type: MailerType::Smtp,
        signature_id: signature.map(|signature| signature.id),
    })
    .await
}

#[laravel::test]
async fn renders_built_in_and_custom_placeholders_case_insensitively(_app: Application) -> laravel::Result<()> {
    let team = Team::factory().create().await?;
    let (contact, recipient) = recipient_for(&team, "Grace Hopper").await?;

    identity(&team, &contact, ContactIdentityType::Email, "grace@example.com").await?;
    identity(&team, &contact, ContactIdentityType::Phone, "+15551234567").await?;
    field(&team, &contact, "Company", "COBOL Inc").await?;

    let html = PlaceholderRenderer::new()
        .render(
            "Hi {{name}} <{{email}}> {{ phone }} {{COMPANY}} {{unknown}}",
            &recipient,
            None,
        )
        .await?;

    assert_eq!(html, "Hi Grace Hopper <grace@example.com> +15551234567 COBOL Inc ");

    Ok(())
}

#[laravel::test]
async fn resolves_custom_fields_whose_names_contain_spaces(_app: Application) -> laravel::Result<()> {
    let team = Team::factory().create().await?;
    let (contact, recipient) = recipient_for(&team, "Ada").await?;

    field(&team, &contact, "Job Title", "Engineer").await?;

    let html = PlaceholderRenderer::new()
        .render("Role: {{Job Title}} / {{ job title }}", &recipient, None)
        .await?;

    assert_eq!(html, "Role: Engineer / Engineer");

    Ok(())
}

#[laravel::test]
async fn resolves_a_body_placeholder_whose_field_name_the_editor_stored_html_escaped(
    _app: Application,
) -> laravel::Result<()> {
    let team = Team::factory().create().await?;
    let (contact, recipient) = recipient_for(&team, "Ada").await?;

    field(&team, &contact, "R&D", "Lab <1>").await?;
    field(&team, &contact, "Price <USD>", "9").await?;

    let renderer = PlaceholderRenderer::new();

    assert_eq!(
        renderer
            .render("<p>{{R&amp;D}} {{Price &lt;USD&gt;}}</p>", &recipient, None)
            .await?,
        "<p>Lab &lt;1&gt; 9</p>"
    );
    assert_eq!(renderer.render_text("{{R&D}}", &recipient).await?, "Lab <1>");

    Ok(())
}

#[laravel::test]
async fn unknown_placeholders_resolve_to_an_empty_string(_app: Application) -> laravel::Result<()> {
    let team = Team::factory().create().await?;
    let (_, recipient) = recipient_for(&team, "Ada").await?;

    assert_eq!(
        PlaceholderRenderer::new()
            .render("Before {{nope}} after", &recipient, None)
            .await?,
        "Before  after"
    );

    Ok(())
}

#[laravel::test]
async fn renders_the_plain_text_connection_signature_inside_a_signature_only_paragraph(
    _app: Application,
) -> laravel::Result<()> {
    let team = Team::factory().create().await?;
    let (_, recipient) = recipient_for(&team, "Grace Hopper").await?;
    let signature = signature(
        &team,
        "Best regards\nAda Lovelace\nTom & Jerry <ada@example.com>",
        false,
    )
    .await?;
    let connection = connection(&team, Some(&signature)).await?;

    let html = PlaceholderRenderer::new()
        .render(
            "<p>Hi {{name}}</p><p>{{ Signature }}</p>",
            &recipient,
            Some(&connection),
        )
        .await?;

    assert_eq!(
        html,
        "<p>Hi Grace Hopper</p><p>Best regards<br />\nAda Lovelace<br />\nTom &amp; Jerry &lt;ada@example.com&gt;</p>"
    );

    Ok(())
}

#[laravel::test]
async fn renders_existing_html_signatures_literally(_app: Application) -> laravel::Result<()> {
    let team = Team::factory().create().await?;
    let (_, recipient) = recipient_for(&team, "Grace").await?;
    let signature = signature(
        &team,
        r#"Line<br>Line &amp; <a href="https://example.com">Sales</a>"#,
        false,
    )
    .await?;
    let connection = connection(&team, Some(&signature)).await?;

    let html = PlaceholderRenderer::new()
        .render("<p>{{signature}}</p>", &recipient, Some(&connection))
        .await?;

    assert_eq!(
        html,
        "<p>Line&lt;br&gt;Line &amp;amp; &lt;a href=&quot;https://example.com&quot;&gt;Sales&lt;/a&gt;</p>"
    );

    Ok(())
}

#[laravel::test]
async fn renders_an_inline_signature_tag_and_leaves_placeholders_in_the_signature_untouched(
    _app: Application,
) -> laravel::Result<()> {
    let team = Team::factory().create().await?;
    let (_, recipient) = recipient_for(&team, "Grace").await?;
    let signature = signature(&team, "Alex {{name}}\r\nSales & Support", false).await?;
    let connection = connection(&team, Some(&signature)).await?;

    let html = PlaceholderRenderer::new()
        .render("<p>Thanks, {{signature}}</p>", &recipient, Some(&connection))
        .await?;

    assert_eq!(html, "<p>Thanks, Alex {{name}}<br />\r\nSales &amp; Support</p>");

    Ok(())
}

#[laravel::test]
async fn falls_back_to_the_team_default_signature_when_the_connection_has_none(
    _app: Application,
) -> laravel::Result<()> {
    let team = Team::factory().create().await?;
    let other = Team::factory().create().await?;
    let (_, recipient) = recipient_for(&team, "Grace").await?;

    signature(&team, "The team\nSales & Support", true).await?;
    signature(&other, "<p>Another team</p>", true).await?;

    let connection = connection(&team, None).await?;

    let html = PlaceholderRenderer::new()
        .render("<p>{{signature}}</p>", &recipient, Some(&connection))
        .await?;

    assert_eq!(html, "<p>The team<br />\nSales &amp; Support</p>");

    Ok(())
}

#[laravel::test]
async fn renders_the_signature_tag_empty_without_a_connection_or_any_signature(
    _app: Application,
) -> laravel::Result<()> {
    let team = Team::factory().create().await?;
    let (_, recipient) = recipient_for(&team, "Grace").await?;
    let connection = connection(&team, None).await?;
    let renderer = PlaceholderRenderer::new();

    assert_eq!(
        renderer
            .render("<p>Bye</p><p>{{signature}}</p>", &recipient, None)
            .await?,
        "<p>Bye</p><p></p>"
    );
    assert_eq!(
        renderer
            .render("<p>Bye</p><p>{{signature}}</p>", &recipient, Some(&connection))
            .await?,
        "<p>Bye</p><p></p>"
    );

    Ok(())
}

async fn markup_recipient(team: &Team) -> laravel::Result<Recipient> {
    let (contact, recipient) = recipient_for(team, "Tom <Ops> & Co").await?;

    field(
        team,
        &contact,
        "website",
        r#""><a href="https://evil.example">click</a>"#,
    )
    .await?;

    Ok(recipient)
}

#[laravel::test]
async fn escapes_contact_values_rendered_into_the_html_body(_app: Application) -> laravel::Result<()> {
    let team = Team::factory().create().await?;
    let signature = signature(&team, "<p>Alex &amp; <b>Sales</b></p>", false).await?;
    let connection = connection(&team, Some(&signature)).await?;
    let recipient = markup_recipient(&team).await?;
    let renderer = PlaceholderRenderer::new();

    let template = r#"<p>Hi {{name}}, <a href="https://example.com/?ref={{website}}">link</a></p>"#;
    let escaped = concat!(
        r#"<p>Hi Tom &lt;Ops&gt; &amp; Co, <a href="https://example.com/?ref=&quot;&gt;&lt;a href=&quot;"#,
        r#"https://evil.example&quot;&gt;click&lt;/a&gt;">link</a></p>"#
    );

    assert_eq!(renderer.render(template, &recipient, None).await?, escaped);
    assert_eq!(
        renderer
            .render(
                &format!("{template}<p>{{{{signature}}}}</p>"),
                &recipient,
                Some(&connection)
            )
            .await?,
        format!("{escaped}<p>&lt;p&gt;Alex &amp;amp; &lt;b&gt;Sales&lt;/b&gt;&lt;/p&gt;</p>")
    );

    Ok(())
}

#[laravel::test]
async fn substitutes_contact_values_unescaped_into_plain_text(_app: Application) -> laravel::Result<()> {
    let team = Team::factory().create().await?;
    let recipient = markup_recipient(&team).await?;

    assert_eq!(
        PlaceholderRenderer::new()
            .render_text("Hi {{ name }} {{nope}}", &recipient)
            .await?,
        "Hi Tom <Ops> & Co "
    );

    Ok(())
}

#[laravel::test]
async fn a_renderer_reads_the_team_fields_once_and_a_new_renderer_sees_new_fields(
    _app: Application,
) -> laravel::Result<()> {
    let team = Team::factory().create().await?;
    let (contact, recipient) = recipient_for(&team, "Ada").await?;

    field(&team, &contact, "Company", "Analytical").await?;

    let renderer = PlaceholderRenderer::new();

    assert_eq!(renderer.render_text("{{company}}", &recipient).await?, "Analytical");

    field(&team, &contact, "Role", "Countess").await?;

    // The same renderer keeps the fields it already read; the next send gets a fresh one.
    assert_eq!(
        renderer.render_text("{{company}}|{{role}}", &recipient).await?,
        "Analytical|"
    );
    assert_eq!(
        PlaceholderRenderer::new()
            .render_text("{{company}}|{{role}}", &recipient)
            .await?,
        "Analytical|Countess"
    );

    Ok(())
}

#[laravel::test]
async fn merge_fields_list_the_built_ins_then_the_teams_fields_by_name(_app: Application) -> laravel::Result<()> {
    let team = Team::factory().create().await?;
    let other = Team::factory().create().await?;
    let (contact, _) = recipient_for(&team, "Ada").await?;
    let (other_contact, _) = recipient_for(&other, "Bob").await?;

    field(&team, &contact, "Zeta", "1").await?;
    field(&team, &contact, "Alpha", "1").await?;
    field(&other, &other_contact, "Other", "1").await?;

    let names: Vec<String> = merge_fields::for_team(team.id)
        .await?
        .into_iter()
        .map(|MergeField { name, label }| {
            assert!(!label.is_empty());
            name
        })
        .collect();

    assert_eq!(names, ["name", "email", "phone", "Alpha", "Zeta"]);

    Ok(())
}
