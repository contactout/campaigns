mod support;

use app::models::{
    Campaign, CampaignEmail, CampaignStatus, CampaignStep, Contact, ContactStatus, EmailStatus, MailerType, Recipient,
    RecipientStatus, Unsubscribe,
};
use app::services::mail::{GmailMessage, InboundMessage, InboundProcessor, ProcessInboundMessage};
use laravel::model::{create, update};
use laravel::testing::prelude::*;
use support::gmail::{bounce, fetch, part, stored_part, text_part};
use support::mail::{SentEmail, sent, sent_email};

fn message(from: &str, subject: &str, text: &str) -> InboundMessage {
    InboundMessage {
        message_id: "inbound-message-id@example.com".to_owned(),
        from_email: Some(from.to_owned()),
        subject: subject.to_owned(),
        text: Some(text.to_owned()),
        ..InboundMessage::default()
    }
}

fn reply() -> InboundMessage {
    InboundMessage {
        message_id: "reply-message-id@example.com".to_owned(),
        in_reply_to: Some("sent-message-id@example.com".to_owned()),
        references: vec!["sent-message-id@example.com".to_owned()],
        ..message("ada@example.com", "Re: Hello", "Sounds great, let us talk.")
    }
}

fn from_gmail(message: GmailMessage) -> InboundMessage {
    InboundMessage {
        message_id: message.message_id,
        in_reply_to: message.in_reply_to,
        references: message.references,
        from_email: message.from_email,
        subject: message.subject,
        text: message.text,
        ..InboundMessage::default()
    }
}

async fn process(fixture: &SentEmail, message: &InboundMessage) -> laravel::Result<()> {
    ProcessInboundMessage.handle(&fixture.connection, message).await
}

async fn email_status(email: &CampaignEmail) -> laravel::Result<EmailStatus> {
    Ok(CampaignEmail::find_or_fail(email.id).await?.status)
}

async fn recipient_status(recipient: &Recipient) -> laravel::Result<RecipientStatus> {
    Ok(Recipient::find_or_fail(recipient.id).await?.status)
}

async fn contact_status(contact: &Contact) -> laravel::Result<ContactStatus> {
    Ok(Contact::find_or_fail(contact.id).await?.status)
}

async fn suppressed(fixture: &SentEmail) -> laravel::Result<Option<String>> {
    Unsubscribe::query()
        .filter(Unsubscribe::team_id.eq(fixture.team.id))
        .value(Unsubscribe::email)
        .await
}

#[laravel::test]
async fn an_inbound_reply_marks_the_email_recipient_and_contact_replied(_app: Application) -> laravel::Result<()> {
    let fixture = sent_email().await?;

    process(&fixture, &reply()).await?;

    let email = CampaignEmail::find_or_fail(fixture.email.id).await?;
    let recipient = Recipient::find_or_fail(fixture.recipient.id).await?;
    let contact = Contact::find_or_fail(fixture.contact.id).await?;

    assert_eq!(email.status, EmailStatus::Replied);
    assert!(email.replied_at.is_some());
    assert_eq!(recipient.status, RecipientStatus::Replied);
    assert!(recipient.last_responded_at.is_some());
    assert_eq!(contact.status, ContactStatus::Replied);
    assert!(contact.last_responded_at.is_some());

    Ok(())
}

#[laravel::test]
async fn a_reply_matched_through_the_references_header_is_recorded(_app: Application) -> laravel::Result<()> {
    let fixture = sent_email().await?;

    let message = InboundMessage {
        in_reply_to: None,
        references: vec![
            "another-message@example.com".to_owned(),
            "sent-message-id@example.com".to_owned(),
        ],
        ..reply()
    };

    process(&fixture, &message).await?;

    assert_eq!(email_status(&fixture.email).await?, EmailStatus::Replied);

    Ok(())
}

/// SMTP sends store the Message-ID bracketed, while a mailbox reader may strip the brackets from
/// In-Reply-To and References.
async fn bracketed_fixture() -> laravel::Result<SentEmail> {
    let mut fixture = sent_email().await?;

    update!(fixture.email {
        message_id: "<sent-message-id@example.com>"
    })
    .await?;

    Ok(fixture)
}

#[laravel::test]
async fn a_reply_whose_in_reply_to_lost_its_angle_brackets_still_matches(_app: Application) -> laravel::Result<()> {
    let fixture = bracketed_fixture().await?;

    let message = InboundMessage {
        in_reply_to: Some("sent-message-id@example.com".to_owned()),
        references: vec![],
        ..reply()
    };

    process(&fixture, &message).await?;

    assert_eq!(email_status(&fixture.email).await?, EmailStatus::Replied);

    Ok(())
}

#[laravel::test]
async fn a_reply_whose_references_lost_their_angle_brackets_still_matches(_app: Application) -> laravel::Result<()> {
    let fixture = bracketed_fixture().await?;

    let message = InboundMessage {
        in_reply_to: None,
        references: vec![
            "another-message@example.com".to_owned(),
            "sent-message-id@example.com".to_owned(),
        ],
        ..reply()
    };

    process(&fixture, &message).await?;

    assert_eq!(email_status(&fixture.email).await?, EmailStatus::Replied);

    Ok(())
}

#[laravel::test]
async fn a_threaded_follow_up_from_the_connections_own_address_is_not_a_reply(
    _app: Application,
) -> laravel::Result<()> {
    let fixture = sent_email().await?;

    let message = InboundMessage {
        from_email: Some("Sender@Example.com".to_owned()),
        text: Some("Just following up on my last email.".to_owned()),
        ..reply()
    };

    process(&fixture, &message).await?;

    assert_eq!(email_status(&fixture.email).await?, EmailStatus::Sent);
    assert_eq!(recipient_status(&fixture.recipient).await?, RecipientStatus::Active);
    assert_ne!(contact_status(&fixture.contact).await?, ContactStatus::Replied);

    Ok(())
}

#[laravel::test]
async fn a_reply_to_another_connections_email_is_not_recorded(_app: Application) -> laravel::Result<()> {
    let fixture = sent_email().await?;
    let other = support::mail::connection(&fixture.team, MailerType::Smtp, support::mail::smtp_settings()).await?;

    ProcessInboundMessage.handle(&other, &reply()).await?;

    assert_eq!(email_status(&fixture.email).await?, EmailStatus::Sent);

    Ok(())
}

#[laravel::test]
async fn a_bounce_report_marks_the_email_recipient_and_contact_bounced(_app: Application) -> laravel::Result<()> {
    let fixture = sent_email().await?;

    process(
        &fixture,
        &message(
            "MAILER-DAEMON@example.com",
            "Undelivered Mail Returned to Sender",
            "This is the mail system at host example.com.\n\n<ada@example.com>: host mx.example.com said: 550 5.1.1 User unknown",
        ),
    )
    .await?;

    assert_eq!(email_status(&fixture.email).await?, EmailStatus::Bounced);

    let recipient = Recipient::find_or_fail(fixture.recipient.id).await?;

    assert_eq!(recipient.status, RecipientStatus::Bounced);
    assert!(recipient.last_delivered_at.is_none());
    assert_eq!(contact_status(&fixture.contact).await?, ContactStatus::Bounced);
    assert_eq!(suppressed(&fixture).await?.as_deref(), Some("ada@example.com"));

    Ok(())
}

#[laravel::test]
async fn a_bounce_skips_the_connections_own_from_address_and_matches_the_real_recipient(
    _app: Application,
) -> laravel::Result<()> {
    let fixture = sent_email().await?;

    process(
        &fixture,
        &message(
            "postmaster@example.com",
            "Delivery Status Notification (Failure)",
            "From: sender@example.com\n\nYour message to ada@example.com could not be delivered.",
        ),
    )
    .await?;

    assert_eq!(email_status(&fixture.email).await?, EmailStatus::Bounced);
    assert_eq!(recipient_status(&fixture.recipient).await?, RecipientStatus::Bounced);

    Ok(())
}

#[laravel::test]
async fn a_bounce_naming_an_unknown_address_leaves_the_campaign_untouched(_app: Application) -> laravel::Result<()> {
    let fixture = sent_email().await?;

    process(
        &fixture,
        &message(
            "postmaster@example.com",
            "Delivery Status Notification (Failure)",
            "Your message to unknown@example.com could not be delivered.",
        ),
    )
    .await?;

    assert_eq!(email_status(&fixture.email).await?, EmailStatus::Sent);
    assert_eq!(recipient_status(&fixture.recipient).await?, RecipientStatus::Active);
    assert_eq!(contact_status(&fixture.contact).await?, ContactStatus::NotContacted);

    Ok(())
}

#[laravel::test]
async fn a_message_that_is_neither_a_reply_nor_a_bounce_is_ignored(_app: Application) -> laravel::Result<()> {
    let fixture = sent_email().await?;

    process(
        &fixture,
        &message("news@example.com", "Weekly digest", "Here is what happened this week."),
    )
    .await?;

    assert_eq!(email_status(&fixture.email).await?, EmailStatus::Sent);
    assert_eq!(recipient_status(&fixture.recipient).await?, RecipientStatus::Active);

    Ok(())
}

#[laravel::test]
async fn a_bounce_report_carrying_threading_headers_is_recorded_as_a_bounce_not_a_reply(
    _app: Application,
) -> laravel::Result<()> {
    let fixture = sent_email().await?;

    let bounce = InboundMessage {
        in_reply_to: Some("sent-message-id@example.com".to_owned()),
        references: vec!["sent-message-id@example.com".to_owned()],
        ..message(
            "MAILER-DAEMON@example.com",
            "Undelivered Mail Returned to Sender",
            "<ada@example.com>: 550 5.1.1 User unknown",
        )
    };

    process(&fixture, &bounce).await?;

    let email = CampaignEmail::find_or_fail(fixture.email.id).await?;

    assert_eq!(email.status, EmailStatus::Bounced);
    assert!(email.replied_at.is_none());
    assert_eq!(recipient_status(&fixture.recipient).await?, RecipientStatus::Bounced);
    assert_eq!(contact_status(&fixture.contact).await?, ContactStatus::Bounced);

    Ok(())
}

#[laravel::test]
async fn a_bounce_matches_the_original_email_by_the_message_id_quoted_in_the_report(
    _app: Application,
) -> laravel::Result<()> {
    let fixture = sent_email().await?;

    // The same contact was emailed later by another campaign on this connection.
    let other = create!(Campaign {
        team_id: fixture.team.id,
        name: "Other",
        status: CampaignStatus::Active,
        mailer_connection_id: Some(fixture.connection.id),
    })
    .await?;
    let other_step = create!(CampaignStep {
        campaign_id: other.id,
        sequence: 1,
        subject: "Other",
        body: "<p>Other</p>",
    })
    .await?;
    let other_recipient = create!(Recipient {
        campaign_id: other.id,
        contact_id: fixture.contact.id,
    })
    .await?;

    let mut later = sent(
        &other,
        &other_step,
        &other_recipient,
        &fixture.connection,
        "later-message-id@example.com",
    )
    .await?;

    update!(later {
        dispatched_at: Some(laravel::now().timestamp() + laravel::time::ToSpan::minutes(1))
    })
    .await?;

    process(
        &fixture,
        &message(
            "MAILER-DAEMON@example.com",
            "Undelivered Mail Returned to Sender",
            "<ada@example.com>: 550 5.1.1 User unknown\n\nMessage-ID: <sent-message-id@example.com>\nSubject: Hello",
        ),
    )
    .await?;

    assert_eq!(email_status(&fixture.email).await?, EmailStatus::Bounced);
    assert_eq!(email_status(&later).await?, EmailStatus::Sent);

    Ok(())
}

#[laravel::test]
async fn a_bounce_matched_by_address_picks_the_latest_email_the_connection_sent(
    _app: Application,
) -> laravel::Result<()> {
    let fixture = sent_email().await?;

    let second = create!(CampaignStep {
        campaign_id: fixture.campaign.id,
        sequence: 2,
        subject: "Second",
        body: "<p>Second</p>",
    })
    .await?;
    let third = create!(CampaignStep {
        campaign_id: fixture.campaign.id,
        sequence: 3,
        subject: "Third",
        body: "<p>Third</p>",
    })
    .await?;

    let mut follow_up = sent(
        &fixture.campaign,
        &second,
        &fixture.recipient,
        &fixture.connection,
        "follow-up-id@example.com",
    )
    .await?;

    update!(follow_up {
        dispatched_at: Some(laravel::now().timestamp() + laravel::time::ToSpan::hours(24))
    })
    .await?;

    let unsent = create!(CampaignEmail {
        campaign_id: fixture.campaign.id,
        campaign_step_id: third.id,
        recipient_id: fixture.recipient.id,
        mailer_connection_id: Some(fixture.connection.id),
        tracker: CampaignEmail::new_tracker(),
        status: EmailStatus::Scheduled,
    })
    .await?;

    process(
        &fixture,
        &message(
            "postmaster@example.com",
            "Delivery Status Notification (Failure)",
            "Your message to ada@example.com could not be delivered.",
        ),
    )
    .await?;

    assert_eq!(email_status(&follow_up).await?, EmailStatus::Bounced);
    assert_eq!(email_status(&fixture.email).await?, EmailStatus::Sent);
    assert_eq!(email_status(&unsent).await?, EmailStatus::Scheduled);

    Ok(())
}

#[laravel::test]
async fn a_reply_to_a_step_whose_subject_reads_like_a_bounce_is_still_a_reply(
    _app: Application,
) -> laravel::Result<()> {
    let fixture = sent_email().await?;

    let message = InboundMessage {
        subject: "Re: Undelivered parcels cost you money".to_owned(),
        text: Some("Tell me more, ada@example.com is the best address.".to_owned()),
        ..reply()
    };

    process(&fixture, &message).await?;

    assert_eq!(email_status(&fixture.email).await?, EmailStatus::Replied);
    assert_eq!(contact_status(&fixture.contact).await?, ContactStatus::Replied);

    Ok(())
}

#[laravel::test]
async fn reading_the_same_reply_again_keeps_the_original_reply_time(app: Application) -> laravel::Result<()> {
    app.freeze_second();

    let fixture = sent_email().await?;

    process(&fixture, &reply()).await?;

    let first = CampaignEmail::find_or_fail(fixture.email.id).await?.replied_at;

    app.travel(10.minutes());

    process(&fixture, &reply()).await?;

    assert_eq!(CampaignEmail::find_or_fail(fixture.email.id).await?.replied_at, first);

    Ok(())
}

/// Bounce reports as the Gmail reader builds them.
async fn gmail_bounce(payload: serde_json::Value, attachments: &[(&str, &str)]) -> InboundMessage {
    from_gmail(fetch(payload, attachments).await.message)
}

#[laravel::test]
async fn a_multipart_gmail_bounce_suppresses_the_address(_app: Application) -> laravel::Result<()> {
    let fixture = sent_email().await?;
    let mut fixture = fixture;

    update!(fixture.email {
        message_id: "<sent-message-id@example.com>"
    })
    .await?;

    process(&fixture, &gmail_bounce(bounce("5.1.1", "Hi Ada"), &[]).await).await?;

    assert_eq!(email_status(&fixture.email).await?, EmailStatus::Bounced);
    assert_eq!(contact_status(&fixture.contact).await?, ContactStatus::Bounced);
    assert_eq!(suppressed(&fixture).await?.as_deref(), Some("ada@example.com"));

    Ok(())
}

#[laravel::test]
async fn a_failure_code_in_the_quoted_original_does_not_condemn_a_delayed_gmail_bounce(
    _app: Application,
) -> laravel::Result<()> {
    let mut fixture = sent_email().await?;

    update!(fixture.email {
        message_id: "<sent-message-id@example.com>"
    })
    .await?;

    let delayed = gmail_bounce(bounce("4.4.1", "Hi Ada\r\n550 5.1.1 is our office suite number"), &[]).await;

    process(&fixture, &delayed).await?;

    assert_eq!(recipient_status(&fixture.recipient).await?, RecipientStatus::Bounced);
    assert_ne!(contact_status(&fixture.contact).await?, ContactStatus::Bounced);
    assert_eq!(suppressed(&fixture).await?, None);

    Ok(())
}

#[laravel::test]
async fn a_bounce_returning_only_the_original_headers_is_matched_by_their_message_id(
    _app: Application,
) -> laravel::Result<()> {
    let mut fixture = sent_email().await?;

    update!(fixture.email {
        message_id: "<sent-message-id@example.com>"
    })
    .await?;

    let inbound = gmail_bounce(
        part(
            "multipart/report",
            None,
            vec![
                text_part(
                    "text/plain",
                    "Delivery to the following recipient failed permanently:\r\n\r\n    someone-else@example.org\r\n",
                ),
                text_part(
                    "message/delivery-status",
                    "Final-Recipient: rfc822; someone-else@example.org\r\nAction: failed\r\nStatus: 5.1.1\r\n",
                ),
                text_part(
                    "text/rfc822-headers",
                    "From: sender@example.com\r\nMessage-ID: <sent-message-id@example.com>\r\nSubject: Hello\r\n",
                ),
            ],
            &[
                ("From", "MAILER-DAEMON@example.org"),
                ("Subject", "Undelivered Mail Returned to Sender"),
            ],
            "",
        ),
        &[],
    )
    .await;

    process(&fixture, &inbound).await?;

    assert_eq!(email_status(&fixture.email).await?, EmailStatus::Bounced);
    assert_eq!(contact_status(&fixture.contact).await?, ContactStatus::Bounced);

    Ok(())
}

#[laravel::test]
async fn a_failure_code_in_returned_original_headers_does_not_condemn_a_policy_refusal(
    _app: Application,
) -> laravel::Result<()> {
    let mut fixture = sent_email().await?;

    update!(fixture.email {
        message_id: "<sent-message-id@example.com>"
    })
    .await?;

    let inbound = gmail_bounce(
        part(
            "multipart/report",
            None,
            vec![
                text_part(
                    "text/plain",
                    "Your message to ada@example.com was rejected by the recipient's server.\r\n",
                ),
                text_part(
                    "message/delivery-status",
                    "Final-Recipient: rfc822; ada@example.com\r\nAction: failed\r\nStatus: 5.7.1\r\n",
                ),
                text_part(
                    "text/rfc822-headers",
                    "From: sender@example.com\r\nMessage-ID: <sent-message-id@example.com>\r\nSubject: Agenda item 550 5.1.1 review\r\n",
                ),
            ],
            &[
                ("From", "MAILER-DAEMON@example.org"),
                ("Subject", "Undelivered Mail Returned to Sender"),
            ],
            "",
        ),
        &[],
    )
    .await;

    process(&fixture, &inbound).await?;

    assert_eq!(recipient_status(&fixture.recipient).await?, RecipientStatus::Bounced);
    assert_ne!(contact_status(&fixture.contact).await?, ContactStatus::Bounced);
    assert_eq!(suppressed(&fixture).await?, None);

    Ok(())
}

#[laravel::test]
async fn report_parts_gmail_stored_as_attachments_suppress_the_address(_app: Application) -> laravel::Result<()> {
    let mut fixture = sent_email().await?;

    update!(fixture.email {
        message_id: "<sent-message-id@example.com>"
    })
    .await?;

    let inbound = gmail_bounce(
        part(
            "multipart/report",
            None,
            vec![
                text_part(
                    "text/plain",
                    "Delivery to the following recipient failed permanently.\r\n",
                ),
                stored_part("message/delivery-status", "dsn-attachment", ""),
                stored_part("text/rfc822-headers", "headers-attachment", ""),
            ],
            &[
                ("From", "Mail Delivery Subsystem <mailer-daemon@googlemail.com>"),
                ("Subject", "Delivery Status Notification (Failure)"),
            ],
            "",
        ),
        &[
            (
                "dsn-attachment",
                "Final-Recipient: rfc822; ada@example.com\r\nAction: failed\r\nStatus: 5.1.1\r\n",
            ),
            (
                "headers-attachment",
                "From: sender@example.com\r\nMessage-ID: <sent-message-id@example.com>\r\n",
            ),
        ],
    )
    .await;

    process(&fixture, &inbound).await?;

    assert_eq!(email_status(&fixture.email).await?, EmailStatus::Bounced);
    assert_eq!(contact_status(&fixture.contact).await?, ContactStatus::Bounced);
    assert_eq!(suppressed(&fixture).await?.as_deref(), Some("ada@example.com"));

    Ok(())
}

/// Process a bounce naming ada@example.com with the given report and say whether it suppressed her.
async fn permanence_of(report: &str) -> laravel::Result<bool> {
    let fixture = sent_email().await?;

    process(
        &fixture,
        &message(
            "MAILER-DAEMON@example.com",
            "Undelivered Mail Returned to Sender",
            report,
        ),
    )
    .await?;

    assert_eq!(email_status(&fixture.email).await?, EmailStatus::Bounced);

    Ok(suppressed(&fixture).await?.is_some())
}

#[laravel::test]
async fn only_a_permanent_report_suppresses_the_address(_app: Application) -> laravel::Result<()> {
    assert!(permanence_of("<ada@example.com>: host said: 550 5.1.1 User unknown").await?);
    assert!(permanence_of("Final-Recipient: rfc822; ada@example.com\nStatus: 5.1.1\n").await?);
    assert!(permanence_of("<ada@example.com>\nDiagnostic-Code: smtp; 550 Mailbox not found\n").await?);

    // Delayed, over quota, refused as spam or by policy: the address may still be good.
    assert!(!permanence_of("<ada@example.com>\nAction: delayed\nStatus: 5.1.1\n").await?);
    assert!(!permanence_of("<ada@example.com>: 552 5.2.2 Mailbox full").await?);
    assert!(!permanence_of("<ada@example.com>: 550 5.7.1 Message rejected").await?);
    assert!(!permanence_of("<ada@example.com> was refused:\n554 Rejected as spam by the content filter\n").await?);
    assert!(permanence_of("<ada@example.com>\n550 Mailbox not found\n").await?);
    assert!(!permanence_of("<ada@example.com> could not be delivered, no code given").await?);

    Ok(())
}

#[laravel::test]
async fn a_failure_in_the_quoted_original_message_is_not_part_of_the_report(_app: Application) -> laravel::Result<()> {
    let report = "<ada@example.com>: delivery failed\n\n--- Original message ---\n550 5.1.1 quoted\n";

    assert!(!permanence_of(report).await?);

    Ok(())
}

#[laravel::test]
async fn a_hard_bounce_records_its_campaign_and_recipient_once(_app: Application) -> laravel::Result<()> {
    let fixture = sent_email().await?;
    let report = message(
        "MAILER-DAEMON@example.com",
        "Undelivered Mail Returned to Sender",
        "<ada@example.com>: host mx.example.com said: 550 5.1.1 User unknown",
    );

    process(&fixture, &report).await?;
    process(&fixture, &report).await?;

    let entries = Unsubscribe::query()
        .filter(Unsubscribe::team_id.eq(fixture.team.id))
        .get()
        .await?;

    assert_eq!(entries.len(), 1, "a repeated report keeps one entry");
    assert_eq!(entries[0].email, "ada@example.com");
    assert_eq!(entries[0].reason.as_deref(), Some("bounce"));
    assert_eq!(entries[0].campaign_id, Some(fixture.campaign.id));
    assert_eq!(entries[0].recipient_id, Some(fixture.recipient.id));

    Ok(())
}

#[laravel::test]
async fn a_delayed_report_bounces_the_recipient_without_condemning_the_address(
    _app: Application,
) -> laravel::Result<()> {
    let fixture = sent_email().await?;

    process(
        &fixture,
        &message(
            "mailer-daemon@googlemail.com",
            "Delivery Status Notification (Delay)",
            "There was a temporary problem delivering your message to ada@example.com. \
             Gmail will retry for 47 more hours.\n\n451 4.4.1 Temporary failure, retry later",
        ),
    )
    .await?;

    assert_eq!(email_status(&fixture.email).await?, EmailStatus::Bounced);
    assert_eq!(recipient_status(&fixture.recipient).await?, RecipientStatus::Bounced);
    assert_eq!(contact_status(&fixture.contact).await?, ContactStatus::NotContacted);
    assert_eq!(suppressed(&fixture).await?, None);

    Ok(())
}

#[laravel::test]
async fn figures_in_a_delayed_report_are_not_read_as_a_permanent_failure(_app: Application) -> laravel::Result<()> {
    let fixture = sent_email().await?;

    process(
        &fixture,
        &message(
            "mailer-daemon@googlemail.com",
            "Delivery Status Notification (Delay)",
            "Delivery to ada@example.com is delayed.\nStatus: 4.4.7\n\n\
             ----- Original message -----\nCall us on 555-0100.\nUser-Agent: Thunderbird/5.2.1",
        ),
    )
    .await?;

    assert_eq!(contact_status(&fixture.contact).await?, ContactStatus::NotContacted);
    assert_eq!(suppressed(&fixture).await?, None);

    Ok(())
}

#[laravel::test]
async fn a_delay_in_a_two_recipient_report_rules_out_a_bounce(_app: Application) -> laravel::Result<()> {
    let fixture = sent_email().await?;

    process(
        &fixture,
        &message(
            "MAILER-DAEMON@example.com",
            "Undelivered Mail Returned to Sender",
            "Final-Recipient: rfc822; ada@example.com\nAction: failed\nStatus: 5.1.1\n\
             Diagnostic-Code: smtp; 550 5.1.1 User unknown\n\n\
             Final-Recipient: rfc822; bob@example.com\nAction: delayed\nStatus: 4.4.1\n\
             Diagnostic-Code: smtp; 451 4.4.1 Temporary failure",
        ),
    )
    .await?;

    assert_eq!(email_status(&fixture.email).await?, EmailStatus::Bounced);
    assert_eq!(recipient_status(&fixture.recipient).await?, RecipientStatus::Bounced);
    assert_eq!(contact_status(&fixture.contact).await?, ContactStatus::NotContacted);
    assert_eq!(suppressed(&fixture).await?, None);

    Ok(())
}

#[laravel::test]
async fn a_real_enhanced_code_wins_over_a_bare_relay_refusal(_app: Application) -> laravel::Result<()> {
    let fixture = sent_email().await?;

    process(
        &fixture,
        &message(
            "MAILER-DAEMON@example.com",
            "Undelivered Mail Returned to Sender",
            "Final-Recipient: rfc822; ada@example.com\nAction: failed\nStatus: 5.1.1\n\
             Diagnostic-Code: smtp; 550 Relay access denied",
        ),
    )
    .await?;

    assert_eq!(contact_status(&fixture.contact).await?, ContactStatus::Bounced);
    assert_eq!(suppressed(&fixture).await?.as_deref(), Some("ada@example.com"));

    Ok(())
}

#[laravel::test]
async fn a_recipient_unknown_reply_that_mentions_a_relay_is_permanent(_app: Application) -> laravel::Result<()> {
    let fixture = sent_email().await?;

    process(
        &fixture,
        &message(
            "MAILER-DAEMON@example.com",
            "Undelivered Mail Returned to Sender",
            "Final-Recipient: rfc822; ada@example.com\nAction: failed\nStatus: 5.1.1\n\
             Diagnostic-Code: smtp; 550 5.1.1 <ada@example.com>: Recipient address rejected: \
             User unknown in relay recipient table",
        ),
    )
    .await?;

    assert_eq!(contact_status(&fixture.contact).await?, ContactStatus::Bounced);
    assert_eq!(suppressed(&fixture).await?.as_deref(), Some("ada@example.com"));

    Ok(())
}

#[laravel::test]
async fn a_report_that_does_not_condemn_the_address_suppresses_nothing(_app: Application) -> laravel::Result<()> {
    let refusals = [
        // A policy on the sender, not an unknown mailbox.
        "<ada@example.com>: host mx.example.com said: 554 5.7.1 Service unavailable; Client host \
         [192.0.2.1] blocked using zen.spamhaus.org\nStatus: 5.7.1",
        "<ada@example.com>: host mx.example.com said: 552 5.2.2 Mailbox full\nStatus: 5.2.2",
        "Delivery to ada@example.com failed.\n\n552 Mailbox full",
        "Delivery to ada@example.com failed.\n\n550 Relay access denied",
        "Final-Recipient: rfc822; ada@example.com\nDiagnostic-Code: smtp; 554 Relay access denied",
        "Status: 4.4.7\nDelivery to ada@example.com is delayed.\n\n\
         ----- Original message -----\nAlex Smith\n555 Market Street, San Francisco",
        "Final-Recipient: rfc822; ada@example.com\nAction: delayed\nDiagnostic-Code: smtp; 550 User unknown",
        "Final-Recipient: rfc822; ada@example.com\nStatus: 4.2.0\n\
         Diagnostic-Code: smtp; 550 5.1.1 User unknown",
        "Delivery to ada@example.com failed.\n\n554 rejected as spam",
        "Delivery to ada@example.com failed.\n\n550 Sender IP is on a blocklist",
        "Delivery to ada@example.com failed.\n\n554 Your server is black listed",
        "Final-Recipient: rfc822; ada@example.com\nDiagnostic-Code: smtp; 550 SPF check failed",
        "Delivery to ada@example.com failed.\n\n550 Client host [5.9.123.45] blocked using zen.spamhaus.org",
        "Delivery to ada@example.com failed.\n\n550 Message rejected by SpamAssassin",
        "Delivery to ada@example.com failed.\n\n550 Rejected: failed SPF.",
        "Delivery to ada@example.com failed.\n\n550 Message rejected due to DMARC policy",
    ];

    for report in refusals {
        assert!(!permanence_of(report).await?, "{report} must not suppress the address");
    }

    Ok(())
}

#[laravel::test]
async fn a_bare_5xx_reply_without_an_enhanced_code_still_condemns_the_address(
    _app: Application,
) -> laravel::Result<()> {
    let replies = [
        "Delivery to ada@example.com failed.\n\n550 User unknown",
        "Delivery to ada@example.com failed.\n\n550-User unknown",
        "Final-Recipient: rfc822; ada@example.com\nDiagnostic-Code: smtp; 550 User unknown",
        "Delivery to ada@example.com failed.\n\n550 User unknown (mx.antispam.example.net)",
        "Delivery to ada@example.com failed.\n\n550 No such user at spf.example.com",
        "Final-Recipient: rfc822; ada@example.com\nStatus: 5.1.1.",
        "Delivery to ada@example.com failed.\n\n554 delivery error: this user doesn't have an account",
    ];

    for reply in replies {
        assert!(permanence_of(reply).await?, "{reply} must suppress the address");
    }

    Ok(())
}

#[laravel::test]
async fn a_hard_bounce_keeps_an_existing_unsubscribe_entry(_app: Application) -> laravel::Result<()> {
    let fixture = sent_email().await?;

    create!(Unsubscribe {
        team_id: fixture.team.id,
        email: "ada@example.com",
        reason: Some("recipient".to_owned()),
    })
    .await?;

    process(
        &fixture,
        &message(
            "MAILER-DAEMON@example.com",
            "Undelivered Mail Returned to Sender",
            "<ada@example.com>: host mx.example.com said: 550 5.1.1 User unknown",
        ),
    )
    .await?;

    let reasons: Vec<Option<String>> = Unsubscribe::query()
        .filter(Unsubscribe::team_id.eq(fixture.team.id))
        .pluck(Unsubscribe::reason)
        .await?;

    assert_eq!(reasons, [Some("recipient".to_owned())]);
    assert_eq!(contact_status(&fixture.contact).await?, ContactStatus::Bounced);

    Ok(())
}
