mod check_campaign_mailboxes;

use laravel::schedule::{self, Schedule};

#[schedule::tasks]
fn schedule(_schedule: &mut Schedule) {}
