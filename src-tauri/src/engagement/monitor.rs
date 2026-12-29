//! Background loop that keeps running engagements up to date.

use std::sync::Arc;
use std::time::Duration;

use super::Service;
use crate::db::engagements;
use crate::error::AppResult;
use crate::model::EngagementStatus;

const IDLE: Duration = Duration::from_secs(2);
/// Findings are read every this many rounds, roughly every 20 seconds.
const FINDINGS_EVERY: u32 = 4;

/// Runs until the process exits. Also picks up engagements that were running
/// when the application was last closed.
pub async fn run(service: Arc<Service>) {
    let mut round: u32 = 0;
    loop {
        if let Err(error) = run_once(&service, round).await {
            tracing::warn!(%error, "monitoring step failed");
        }
        round = round.wrapping_add(1);
        tokio::time::sleep(IDLE).await;
    }
}

async fn run_once(service: &Service, round: u32) -> AppResult<()> {
    for engagement in engagements::running(service.db()).await? {
        let (tick, tail) = tokio::join!(service.tick(&engagement), service.tail(&engagement));
        for error in [tick.err(), tail.err()].into_iter().flatten() {
            tracing::warn!(%error, engagement = %engagement.id, "could not follow the engagement");
        }
        if engagement.status == EngagementStatus::Executing && round.is_multiple_of(FINDINGS_EVERY) {
            service.sync_findings(&engagement.id).await?;
        }
    }
    Ok(())
}
