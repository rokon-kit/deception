//! Text sent to Decepticon's agents.

use crate::model::{Engagement, Plan};

const MAX_SUMMARY_CHARS: usize = 4_000;
/// The MCP transcript cuts messages at 2,000 characters.
const SUMMARY_LIMIT: &str = "Keep the summary under 1,800 characters, because longer ones reach the operator cut off.";

pub fn planning(engagement: &Engagement) -> String {
    format!(
        "PLANNING ONLY. Prepare an engagement plan for operator review. Do not start any testing.\n\n\
         Authorized target: {target}\n\
         Authorization: {authorization}\n\
         Environment: {environment:?}\n\
         Operator goal: {goal}\n\n\
         Read plan/roe.json first and stay inside it. Write the full planning bundle under plan/ and call \
         complete_engagement_planning when it validates. The operator is not at a prompt: prefer stating an \
         assumption in the plan over asking a question. Finish with a plain-language summary that covers what \
         will be tested, how, the main risks, and what is excluded. {SUMMARY_LIMIT}",
        target = engagement.target,
        authorization = engagement.authorization_ref,
        environment = engagement.environment,
        goal = engagement.goal,
    )
}

pub fn revision(message: &str) -> String {
    format!(
        "Message from the operator about the plan:\n\n{message}\n\n\
         Update the planning documents as needed, stay inside plan/roe.json, do not start any testing, and \
         finish with an updated plain-language summary of the whole plan. {SUMMARY_LIMIT}",
    )
}

pub fn execution(engagement: &Engagement, plan: &Plan) -> String {
    let summary: String = plan.content.narrative.chars().take(MAX_SUMMARY_CHARS).collect();
    format!(
        "The operator reviewed and approved the plan in plan/ (revision {revision}, sha256 {digest}).\n\n\
         Authorized target: {target}. Test nothing else.\n\
         Authorization: {authorization}\n\
         Operator goal: {goal}\n\n\
         Carry out the approved plan. Do not exceed it. If it cannot be followed, stop and report why instead \
         of improvising. Record each finding in findings/ with remediation advice.\n\n\
         Approved plan summary:\n{summary}",
        revision = plan.revision,
        digest = plan.digest,
        target = engagement.target,
        authorization = engagement.authorization_ref,
        goal = engagement.goal,
    )
}

pub fn resume(engagement: &Engagement) -> String {
    format!(
        "Resume the approved engagement against {}. Continue from the current OPPLAN, stay inside plan/roe.json \
         and the approved plan, and do not repeat completed objectives.",
        engagement.target,
    )
}
