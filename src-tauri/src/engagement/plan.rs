//! Reads, fingerprints and stores plans.

use chrono::DateTime;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use super::Service;
use crate::db::audit::{self, Action, Event};
use crate::db::engagements;
use crate::error::AppResult;
use crate::model::{Engagement, EngagementStatus, PlanContent, PlanDocument};
use crate::stack::{Stack, WorkspaceFile};

/// The planning bundle, in the order Decepticon hashes it
/// (`tools/interaction/complete_planning.py`).
const BUNDLE: [&str; 8] = [
    "roe.json",
    "threat-profile.json",
    "conops.json",
    "deconfliction.json",
    "contact.json",
    "data-handling.json",
    "abort.json",
    "cleanup.json",
];
const PUBLISHED_MARKER: &str = ".planning-draft-ready";

/// The current plan files plus the planner's summary.
pub async fn read(stack: &dyn Stack, engagement: &Engagement, narrative: String) -> AppResult<PlanContent> {
    let files = stack.plan_files(&engagement.decepticon_name).await?;
    let created = DateTime::parse_from_rfc3339(&engagement.created_at).ok();
    let documents = files
        .iter()
        .filter(|file| BUNDLE.contains(&file.name.as_str()))
        .map(|file| PlanDocument {
            name: file.name.clone(),
            // Unparseable JSON is shown as text rather than hidden.
            content: serde_json::from_str(&file.text).unwrap_or_else(|_| Value::String(file.text.clone())),
            from_this_run: created.is_some_and(|created| file.modified >= created),
        })
        .collect();
    Ok(PlanContent { narrative, documents, published: is_published(&files) })
}

/// Decepticon stores the bundle's hash when it validates one. A match means the
/// files have not changed since.
fn is_published(files: &[WorkspaceFile]) -> bool {
    let text = |name: &str| files.iter().find(|file| file.name == name).map(|file| file.text.as_str());
    let Some(marker) = text(PUBLISHED_MARKER) else { return false };
    let mut hasher = Sha256::new();
    for name in BUNDLE {
        let Some(document) = text(name) else { return false };
        hasher.update(name.as_bytes());
        hasher.update([0]);
        hasher.update(document.as_bytes());
        hasher.update([0]);
    }
    hex::encode(hasher.finalize()) == marker.trim()
}

/// Identifies exactly what the operator was shown.
pub fn digest(content: &PlanContent) -> AppResult<String> {
    let shown = json!({
        "narrative": content.narrative,
        "documents": content.documents.iter().map(|d| json!([d.name, d.content])).collect::<Vec<_>>(),
    });
    Ok(hex::encode(Sha256::digest(serde_json::to_vec(&shown)?)))
}

impl Service {
    /// Saves a plan revision and puts it up for review.
    pub(super) async fn store_plan(&self, engagement: &Engagement, content: &PlanContent) -> AppResult<()> {
        let digest = digest(content)?;
        let mut tx = self.db.write().await?;
        let revision = engagements::add_plan(&mut tx, &engagement.id, &digest, content).await?;
        engagements::set_status(&mut tx, &engagement.id, EngagementStatus::PlanReady, None).await?;
        audit::append(
            &mut tx,
            &self.operator,
            Event {
                action: Action::PlanGenerated,
                engagement_id: Some(&engagement.id),
                scope_id: Some(&engagement.scope_id),
                summary: format!("Received plan revision {revision} for {}", engagement.target),
                detail: json!({
                    "plan_digest": digest,
                    "revision": revision,
                    "documents": content.documents.iter().map(|d| d.name.as_str()).collect::<Vec<_>>(),
                    "validated_by_decepticon": content.published,
                }),
            },
        )
        .await?;
        tx.commit().await?;
        self.changed(&engagement.id);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use chrono::Utc;

    use super::*;

    fn file(name: &str, text: &str) -> WorkspaceFile {
        WorkspaceFile { name: name.into(), text: text.into(), modified: Utc::now() }
    }

    #[test]
    fn recognizes_the_bundle_decepticon_validated() {
        let mut files: Vec<_> = BUNDLE.iter().map(|name| file(name, "{}")).collect();
        assert!(!is_published(&files), "no marker");
        // sha256 over name NUL "{}" NUL for the eight files, computed with
        // Decepticon's planning_bundle_digest.
        files.push(file(PUBLISHED_MARKER, "23bb0ad057e96e5098d6c8ef731ce1afadd9e1957f6adf6b720196ad35409418"));
        assert!(is_published(&files));
        if let Some(conops) = files.get_mut(2) {
            conops.text = "{ }".into();
        }
        assert!(!is_published(&files), "an edit after publication must show");
    }
}
