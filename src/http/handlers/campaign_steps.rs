use laravel::prelude::*;
use laravel::routing::Bound;
use laravel::time::civil::Time;
use laravel::validation::{InvalidInput, Rule, Rules, Sometimes, ValidatesRequest};
use serde_json::Value;

use crate::actions::campaigns::{StepData, delete_step, reorder_steps, save_step};
use crate::http::handlers::campaigns::abort_if_archived;
use crate::http::params::StepParam;
use crate::models::{Campaign, CampaignStep, CurrentTeam};
use crate::support::known_placeholders::KnownPlaceholders;
use crate::support::merge_fields;
use crate::support::scoped::TeamScoped;
use crate::support::toast;

#[laravel::input]
pub struct StepInput {
    #[validate(required, max_length(255))]
    pub subject: String,
    #[validate(required)]
    pub body: String,
    #[validate(required, min_value(0), max_value(365))]
    pub day: i64,
    #[validate(date_format("%H:%M"))]
    pub time: Option<String>,
    pub is_threaded: Sometimes<bool>,
}

impl ValidatesRequest for StepInput {
    async fn authorize(request: &Request) -> laravel::Result<bool> {
        request.authenticated().await
    }

    async fn rules(&self, request: &Request, rules: Rules) -> laravel::Result<Rules> {
        let team: CurrentTeam = request.model("current_team").await?;
        let fields = merge_fields::for_team(team.id).await?;

        Ok(rules
            .field("subject", [Rule::custom(KnownPlaceholders::new(&fields, false, false))])
            .field("body", [Rule::custom(KnownPlaceholders::new(&fields, true, true))]))
    }
}

impl StepInput {
    fn data(self) -> StepData {
        let time = self.time.as_deref().and_then(|time| {
            let (hour, minute) = time.split_once(':')?;

            Time::new(hour.parse().ok()?, minute.parse().ok()?, 0, 0).ok()
        });

        StepData {
            subject: self.subject,
            body: self.body,
            day: self.day,
            time,
            is_threaded: self.is_threaded.present().copied().unwrap_or(false),
        }
    }
}

pub async fn store(
    Bound(team): Bound<CurrentTeam>,
    campaign: Campaign,
    Valid(input): Valid<StepInput>,
) -> laravel::Result<Redirect> {
    let campaign = campaign.in_team(&team)?;

    abort_if_archived(&campaign)?;

    save_step(&campaign, input.data(), None).await?;

    toast::success("Step created.")?;

    Ok(Redirect::back())
}

/// The step of the campaign, `404` when it belongs to another campaign.
fn step_of(campaign: &Campaign, step: StepParam) -> laravel::Result<CampaignStep> {
    laravel::abort_unless(step.0.campaign_id == campaign.id, 404)?;

    Ok(step.0)
}

pub async fn update(
    Bound(team): Bound<CurrentTeam>,
    campaign: Campaign,
    Bound(step): Bound<StepParam>,
    Valid(input): Valid<StepInput>,
) -> laravel::Result<Redirect> {
    let campaign = campaign.in_team(&team)?;
    let mut step = step_of(&campaign, step)?;

    abort_if_archived(&campaign)?;

    save_step(&campaign, input.data(), Some(&mut step)).await?;

    toast::success("Step updated.")?;

    Ok(Redirect::back())
}

pub async fn destroy(
    Bound(team): Bound<CurrentTeam>,
    campaign: Campaign,
    Bound(step): Bound<StepParam>,
) -> laravel::Result<Redirect> {
    let campaign = campaign.in_team(&team)?;
    let step = step_of(&campaign, step)?;

    abort_if_archived(&campaign)?;

    delete_step(&step).await?;

    toast::success("Step deleted.")?;

    Ok(Redirect::back())
}

#[laravel::input]
pub struct ReorderInput {
    #[validate(required, max_items(10000))]
    pub steps: Vec<Value>,
}

impl ValidatesRequest for ReorderInput {
    async fn authorize(request: &Request) -> laravel::Result<bool> {
        request.authenticated().await
    }
}

pub async fn reorder(
    Bound(team): Bound<CurrentTeam>,
    campaign: Campaign,
    Valid(input): Valid<ReorderInput>,
) -> laravel::Result<Redirect> {
    let campaign = campaign.in_team(&team)?;
    let mut errors = InvalidInput::new();
    let mut ids = Vec::new();

    for (index, value) in input.steps.iter().enumerate() {
        let id = match value {
            Value::Number(number) => number.as_i64(),
            Value::String(text) => text.trim().parse().ok(),
            _ => None,
        };

        match id {
            Some(id) => ids.push((index, id)),
            None => {
                errors.add(
                    format!("steps.{index}"),
                    format!("The steps.{index} field must be an integer."),
                );
            }
        }
    }

    let step_ids: Vec<i64> = campaign.ordered_steps().await?.iter().map(|step| step.id).collect();

    for (index, id) in &ids {
        if !step_ids.contains(id) {
            errors.add(
                format!("steps.{index}"),
                format!("The selected steps.{index} is invalid."),
            );
        } else if ids.iter().filter(|(_, other)| other == id).count() > 1 {
            errors.add(
                format!("steps.{index}"),
                format!("The steps.{index} field has a duplicate value."),
            );
        }
    }

    // The submitted ids must be a permutation of every step in the campaign: renumbering only a
    // subset would leave two steps sharing a sequence.
    if errors.is_empty() {
        let mut submitted: Vec<i64> = ids.iter().map(|(_, id)| *id).collect();
        submitted.sort_unstable();
        let mut expected = step_ids.clone();
        expected.sort_unstable();

        if submitted != expected {
            errors.add(
                "steps",
                "The steps must include every step of the campaign exactly once.",
            );
        }
    }

    if !errors.is_empty() {
        return Err(errors.into());
    }

    abort_if_archived(&campaign)?;

    reorder_steps(&campaign, &ids.iter().map(|(_, id)| *id).collect::<Vec<_>>()).await?;

    toast::success("Steps reordered.")?;

    Ok(Redirect::back())
}
