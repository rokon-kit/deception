#![allow(clippy::unwrap_used)]

use std::sync::Mutex as StdMutex;

use chrono::Utc;
use mockall::predicate::{always, eq, function};

use super::*;
use crate::db::testing;
use crate::findings::{MockGraphSource, RawGraph};
use crate::mcp::{
    FindingsResult, MockDecepticonApi, RunHandle, RunStatus, StatusResult, Transcript, TranscriptMessage, WatchResult,
};
use crate::model::{EngagementDetail, ModelProfile, ScanMode, Scope};
use crate::stack::{MockStack, StackSnapshot, WorkspaceFile};

const TARGET: &str = "10.10.0.5";

#[derive(Default)]
struct Recorder(StdMutex<Vec<BackendEvent>>);

impl EventSink for Recorder {
    fn emit(&self, event: BackendEvent) {
        self.0.lock().unwrap().push(event);
    }
}

fn snapshot(engagement: &str, in_scope: &[&str], profile: &str) -> StackSnapshot {
    StackSnapshot {
        engagement: Some(engagement.into()),
        model_profile: Some(profile.into()),
        roe: Some(json!({ "machine_enforcement": { "in_scope": in_scope } }).to_string()),
    }
}

fn plan_file(text: &str) -> WorkspaceFile {
    WorkspaceFile { name: "conops.json".into(), text: text.into(), modified: Utc::now() + chrono::Duration::hours(1) }
}

struct World {
    db: Db,
    scope: Scope,
    _dir: tempfile::TempDir,
}

impl World {
    async fn new() -> Self {
        let (db, dir) = testing::db().await;
        let scope = testing::scope(&db, "Lab", TARGET).await;
        Self { db, scope, _dir: dir }
    }

    fn service(&self, api: MockDecepticonApi, stack: MockStack) -> Service {
        let mut graph = MockGraphSource::new();
        graph.expect_fetch().returning(|_| Ok(RawGraph::default()));
        let events = Arc::new(Recorder::default());
        Service::new(self.db.clone(), Arc::new(api), Arc::new(stack), Arc::new(graph), events, "alice".into())
    }

    fn input(&self) -> NewEngagement {
        NewEngagement {
            scope_id: self.scope.id.clone(),
            goal: "Check the login flow".into(),
            model_profile: ModelProfile::Eco,
            scan_mode: ScanMode::Quick,
        }
    }

    async fn detail(&self, id: &str) -> EngagementDetail {
        engagements::detail(&self.db, id).await.unwrap()
    }

    async fn actions(&self) -> Vec<String> {
        let mut log: Vec<_> = audit::list(&self.db, None, 100).await.unwrap().into_iter().map(|e| e.action).collect();
        log.reverse();
        log
    }

    /// Creates an engagement and brings it to `plan_ready`.
    async fn planned(&self) -> EngagementDetail {
        let service = self.service(planner_api(), stack("{}"));
        let engagement = service.create(self.input()).await.unwrap();
        service.tick(&engagement).await.unwrap();
        let detail = self.detail(&engagement.id).await;
        assert_eq!(detail.engagement.status, EngagementStatus::PlanReady);
        detail
    }

    async fn executing(&self) -> Engagement {
        let planned = self.planned().await;
        let digest = planned.plan.unwrap().digest;
        let service = self.service(executing_api(), stack("{}"));
        service.approve_and_execute(&planned.engagement.id, &digest, true).await.unwrap()
    }
}

/// A stack whose configuration matches the approved scope.
fn stack(conops: &'static str) -> MockStack {
    stack_with(snapshot("lab-one", &[TARGET], "eco"), conops)
}

fn stack_with(snapshot: StackSnapshot, conops: &'static str) -> MockStack {
    let mut stack = MockStack::new();
    stack.expect_snapshot().returning(move || Ok(snapshot.clone()));
    stack.expect_plan_files().returning(move |_| Ok(vec![plan_file(conops)]));
    stack.expect_finding_files().returning(|_| Ok(vec![]));
    stack
}

/// An API that fails the test if anything is started.
fn idle_api() -> MockDecepticonApi {
    let mut api = MockDecepticonApi::new();
    api.expect_check_contract().returning(|| Ok(()));
    api.expect_start_engagement().never();
    api.expect_send_message().never();
    api
}

fn starting_api(assistant: &'static str, thread: &'static str) -> MockDecepticonApi {
    let mut api = MockDecepticonApi::new();
    api.expect_check_contract().returning(|| Ok(()));
    api.expect_start_engagement()
        .once()
        .withf(move |request| {
            request.assistant == assistant && request.target == TARGET && request.engagement_name == "lab-one"
        })
        .returning(move |request| {
            Ok(StartResult {
                engagement_name: request.engagement_name,
                thread_id: thread.into(),
                run_id: "r".into(),
                assistant: request.assistant.into(),
                status: "pending".into(),
            })
        });
    api
}

fn executing_api() -> MockDecepticonApi {
    starting_api(ORCHESTRATOR, "exec")
}

fn report(api: &mut MockDecepticonApi, status: RunStatus, messages: Vec<TranscriptMessage>) {
    api.expect_status()
        .returning(move |thread| Ok(StatusResult { thread_id: thread.into(), run_id: Some("r".into()), status }));
    api.expect_transcript().returning(move |_, after| {
        let total = i64::try_from(messages.len()).unwrap();
        let messages: Vec<_> = messages.iter().filter(|m| m.index >= after).cloned().collect();
        Ok(Transcript { run_status: status, total, next_index: total, messages })
    });
    api.expect_findings().returning(|_| Ok(FindingsResult { available: false, result_count: 0, sarif: None }));
    api.expect_state().returning(|_| Err(AppError::Unreachable("no state".into())));
}

fn say(index: i64, text: &str, calls: &[&str]) -> TranscriptMessage {
    TranscriptMessage {
        index,
        role: "assistant".into(),
        text: text.into(),
        tool_calls: calls.iter().map(ToString::to_string).collect(),
        name: None,
    }
}

fn planner_api() -> MockDecepticonApi {
    let mut api = starting_api(PLANNER, "plan");
    report(&mut api, RunStatus::Success, vec![say(0, "We will test the login flow.", &[])]);
    api
}

#[tokio::test]
async fn runs_from_scope_to_completion_with_a_full_audit_trail() {
    let world = World::new().await;
    let engagement = world.executing().await;
    assert_eq!(engagement.status, EngagementStatus::Executing);
    assert_eq!(engagement.execution_thread_id.as_deref(), Some("exec"));

    let mut api = idle_api();
    report(&mut api, RunStatus::Success, vec![say(0, "Done.", &["task(recon)"])]);
    world.service(api, stack("{}")).tick(&engagement).await.unwrap();

    let detail = world.detail(&engagement.id).await;
    assert_eq!(detail.engagement.status, EngagementStatus::Completed);
    let approval = detail.approval.unwrap();
    assert_eq!(approval.approved_by, "alice");
    assert_eq!(Some(approval.plan_digest), detail.plan.map(|p| p.digest));
    assert_eq!(
        world.actions().await,
        [
            "scope_created",
            "engagement_created",
            "plan_generated",
            "plan_approved",
            "execution_started",
            "engagement_completed"
        ],
    );
    assert!(audit::verify(&world.db).await.unwrap().intact);
}

#[tokio::test]
async fn nothing_executes_without_acknowledgement_or_with_the_wrong_plan() {
    let world = World::new().await;
    let planned = world.planned().await;
    let id = &planned.engagement.id;
    let digest = planned.plan.unwrap().digest;
    let service = world.service(idle_api(), stack("{}"));
    assert!(matches!(service.approve_and_execute(id, &digest, false).await, Err(AppError::Validation(_))));
    assert!(matches!(service.approve_and_execute(id, "0000", true).await, Err(AppError::Blocked(_))));
    assert!(world.detail(id).await.approval.is_none());
}

#[tokio::test]
async fn an_engagement_still_planning_cannot_be_approved() {
    let world = World::new().await;
    let engagement = world.service(planner_api(), stack("{}")).create(world.input()).await.unwrap();
    let result = world.service(idle_api(), stack("{}")).approve_and_execute(&engagement.id, "", true).await;
    assert!(matches!(result, Err(AppError::Blocked(_))));
}

#[tokio::test]
async fn plan_files_changed_after_review_force_a_new_review() {
    let world = World::new().await;
    let planned = world.planned().await;
    let id = &planned.engagement.id;
    let digest = planned.plan.unwrap().digest;
    let service = world.service(idle_api(), stack(r#"{"kill_chain": ["something new"]}"#));
    let error = service.approve_and_execute(id, &digest, true).await.unwrap_err();
    assert!(error.to_string().contains("changed on disk"), "{error}");
    let after = world.detail(id).await;
    assert_eq!(after.engagement.status, EngagementStatus::PlanReady);
    assert_eq!(after.plan.unwrap().revision, 2);
    assert!(after.approval.is_none());
}

/// Every way the stack can disagree with the approved scope stops both the
/// first planning call and a later execution.
#[tokio::test]
async fn the_gate_refuses_every_mismatch() {
    let expired = json!({ "machine_enforcement": {
        "in_scope": [TARGET],
        "authorized_windows": [{ "start": "2020-01-01T00:00:00Z", "end": "2020-01-02T00:00:00Z" }],
    }});
    let bad_stacks = [
        ("not", snapshot("lab-one", &["10.10.0.6"], "eco")),
        ("also allow 10.10.0.6", snapshot("lab-one", &[TARGET, "10.10.0.6"], "eco")),
        ("also allow 10.10.0.0/24", snapshot("lab-one", &["10.10.0.0/24"], "eco")),
        ("profile", snapshot("lab-one", &[TARGET], "max")),
        ("in-scope list is empty", snapshot("lab-one", &[], "eco")),
        ("no plan/roe.json", StackSnapshot { roe: None, ..snapshot("lab-one", &[TARGET], "eco") }),
        ("time window", StackSnapshot { roe: Some(expired.to_string()), ..snapshot("lab-one", &[TARGET], "eco") }),
        ("not bound", StackSnapshot { engagement: None, ..snapshot("lab-one", &[TARGET], "eco") }),
    ];
    for (reason, bad) in bad_stacks {
        let world = World::new().await;
        let service = world.service(idle_api(), stack_with(bad.clone(), "{}"));
        let error = service.create(world.input()).await.unwrap_err();
        assert!(matches!(error, AppError::Blocked(_)) && error.to_string().contains(reason), "{reason}: {error}");
        assert!(engagements::list(&world.db).await.unwrap().is_empty());

        let planned = world.planned().await;
        let digest = planned.plan.unwrap().digest;
        let service = world.service(idle_api(), stack_with(bad, "{}"));
        let error = service.approve_and_execute(&planned.engagement.id, &digest, true).await.unwrap_err();
        assert!(error.to_string().contains(reason), "{reason}: {error}");
        assert!(world.detail(&planned.engagement.id).await.approval.is_none());
        assert_eq!(world.actions().await.last().unwrap(), "action_blocked", "refusals are on record");
    }
}

#[tokio::test]
async fn a_switched_stack_or_changed_scope_blocks_execution() {
    let world = World::new().await;
    let planned = world.planned().await;
    let digest = planned.plan.unwrap().digest;
    let id = &planned.engagement.id;

    let switched = stack_with(snapshot("lab-two", &[TARGET], "eco"), "{}");
    let error = world.service(idle_api(), switched).approve_and_execute(id, &digest, true).await.unwrap_err();
    assert!(error.to_string().contains("switched"), "{error}");

    scopes::set_active(&world.db, "bob", &world.scope.id, false).await.unwrap();
    let error = world.service(idle_api(), stack("{}")).approve_and_execute(id, &digest, true).await.unwrap_err();
    assert!(error.to_string().contains("deactivated"), "{error}");

    scopes::set_active(&world.db, "bob", &world.scope.id, true).await.unwrap();
    let mut edited = testing::scope_input("Lab", TARGET);
    edited.authorization_ref = "A different contract".into();
    scopes::update(&world.db, "bob", &world.scope.id, edited).await.unwrap();
    let error = world.service(idle_api(), stack("{}")).approve_and_execute(id, &digest, true).await.unwrap_err();
    assert!(error.to_string().contains("edited"), "{error}");
}

#[tokio::test]
async fn free_text_cannot_name_another_target() {
    let world = World::new().await;
    let service = world.service(idle_api(), stack("{}"));
    let input = NewEngagement { goal: "Also scan 10.10.0.77".into(), ..world.input() };
    let error = service.create(input).await.unwrap_err();
    assert!(error.to_string().contains("10.10.0.77"), "{error}");

    let planned = world.planned().await;
    let result = service.request_plan_changes(&planned.engagement.id, "include https://other.example.com").await;
    assert!(matches!(result, Err(AppError::Validation(_))));
}

#[tokio::test]
async fn requested_changes_produce_a_revision_that_needs_its_own_approval() {
    let world = World::new().await;
    let planned = world.planned().await;
    let id = &planned.engagement.id;
    let old_digest = planned.plan.unwrap().digest;

    let mut api = MockDecepticonApi::new();
    api.expect_check_contract().returning(|| Ok(()));
    api.expect_send_message()
        .once()
        .with(eq("plan"), function(|m: &str| m.contains("Skip brute force")), eq(PLANNER))
        .returning(|thread, _, _| Ok(RunHandle { thread_id: thread.into(), run_id: "r2".into() }));
    report(
        &mut api,
        RunStatus::Success,
        vec![say(0, "We will test the login flow.", &[]), say(1, "Updated plan.", &[])],
    );
    let service = world.service(api, stack("{}"));
    service.request_plan_changes(id, "Skip brute force").await.unwrap();
    service.tick(&world.detail(id).await.engagement).await.unwrap();

    let plan = world.detail(id).await.plan.unwrap();
    assert_eq!((plan.revision, plan.content.narrative.as_str()), (2, "Updated plan."));
    let result = world.service(idle_api(), stack("{}")).approve_and_execute(id, &old_digest, true).await;
    assert!(matches!(result, Err(AppError::Blocked(_))));
}

#[tokio::test]
async fn a_planner_question_is_shown_to_the_operator() {
    let world = World::new().await;
    let mut api = starting_api(PLANNER, "plan");
    report(&mut api, RunStatus::Success, vec![say(0, "", &["ask_user_question"])]);
    api.expect_watch().returning(|_, _| {
        let data = r#"{"type": "ask_user_question", "question": "How deep?"}"#.into();
        Ok(WatchResult {
            run_status: RunStatus::Running,
            events: vec![crate::mcp::StreamEvent { event: "custom".into(), data }],
        })
    });
    let service = world.service(api, stack("{}"));
    let engagement = service.create(world.input()).await.unwrap();
    service.tail(&engagement).await.unwrap();
    service.tick(&engagement).await.unwrap();
    let engagement = world.detail(&engagement.id).await.engagement;
    assert_eq!(engagement.status, EngagementStatus::PlanInput);
    assert_eq!(engagement.status_note.as_deref(), Some("How deep?"));
}

#[tokio::test]
async fn pause_resume_and_stop() {
    let world = World::new().await;
    let engagement = world.executing().await;
    let id = &engagement.id;
    let mut api = MockDecepticonApi::new();
    api.expect_check_contract().returning(|| Ok(()));
    api.expect_cancel().times(2).with(eq("exec")).returning(|_| Ok(true));
    api.expect_send_message()
        .once()
        .with(eq("exec"), always(), eq(ORCHESTRATOR))
        .returning(|thread, _, _| Ok(RunHandle { thread_id: thread.into(), run_id: "r2".into() }));
    let service = world.service(api, stack("{}"));
    service.pause(id).await.unwrap();
    assert_eq!(world.detail(id).await.engagement.status, EngagementStatus::Paused);
    service.resume(id).await.unwrap();
    assert_eq!(world.detail(id).await.engagement.status, EngagementStatus::Executing);
    service.stop(id).await.unwrap();
    let stopped = world.detail(id).await.engagement;
    assert_eq!(stopped.status, EngagementStatus::Stopped);
    assert!(stopped.finished_at.is_some());
    assert!(matches!(service.resume(id).await, Err(AppError::Blocked(_))), "stopped is final");
}

#[tokio::test]
async fn resume_passes_the_gate_again() {
    let world = World::new().await;
    let engagement = world.executing().await;
    let mut api = idle_api();
    api.expect_cancel().returning(|_| Ok(true));
    let widened = stack_with(snapshot("lab-one", &[TARGET, "10.10.0.6"], "eco"), "{}");
    let service = world.service(api, widened);
    service.pause(&engagement.id).await.unwrap();
    assert!(matches!(service.resume(&engagement.id).await, Err(AppError::Blocked(_))));
}

#[tokio::test]
async fn a_failed_cancel_is_never_reported_as_stopped() {
    let world = World::new().await;
    let engagement = world.executing().await;
    let mut api = idle_api();
    api.expect_cancel().returning(|_| Err(AppError::Unreachable("down".into())));
    assert!(world.service(api, stack("{}")).stop(&engagement.id).await.is_err());
    assert_eq!(world.detail(&engagement.id).await.engagement.status, EngagementStatus::Executing);
}

#[tokio::test]
async fn open_objectives_keep_the_engagement_resumable() {
    let world = World::new().await;
    let engagement = world.executing().await;
    let mut api = idle_api();
    report(&mut api, RunStatus::Success, vec![say(0, "Turn over.", &[])]);
    let mut stack = MockStack::new();
    stack.expect_finding_files().returning(|_| Ok(vec![]));
    stack.expect_plan_files().returning(|_| {
        let opplan = json!({ "objectives": [
            { "id": "1", "title": "a", "phase": "recon", "status": "completed" },
            { "id": "2", "title": "b", "phase": "reporting", "status": "blocked" },
        ]});
        Ok(vec![WorkspaceFile { name: "opplan.json".into(), ..plan_file(&opplan.to_string()) }])
    });
    let service = world.service(api, stack);
    service.tick(&engagement).await.unwrap();
    let after = world.detail(&engagement.id).await.engagement;
    assert_eq!(after.status, EngagementStatus::Paused);
    assert!(after.status_note.unwrap().contains("1 open"));
}

#[tokio::test]
async fn only_one_engagement_may_be_open() {
    let world = World::new().await;
    world.planned().await;
    let error = world.service(idle_api(), stack("{}")).create(world.input()).await.unwrap_err();
    assert!(error.to_string().contains("still open"), "{error}");
}

#[tokio::test]
async fn a_refused_start_can_be_retried_but_a_lost_reply_cannot() {
    let world = World::new().await;
    let planned = world.planned().await;
    let id = &planned.engagement.id;
    let digest = planned.plan.unwrap().digest;
    let failing = |error: fn() -> AppError| {
        let mut api = MockDecepticonApi::new();
        api.expect_check_contract().returning(|| Ok(()));
        api.expect_start_engagement().once().returning(move |_| Err(error()));
        api
    };
    let refused = failing(|| AppError::Tool("busy".into()));
    assert!(world.service(refused, stack("{}")).approve_and_execute(id, &digest, true).await.is_err());
    assert_eq!(world.detail(id).await.engagement.status, EngagementStatus::PlanReady);

    let lost = failing(|| AppError::Unreachable("timeout".into()));
    assert!(world.service(lost, stack("{}")).approve_and_execute(id, &digest, true).await.is_err());
    let engagement = world.detail(id).await.engagement;
    assert_eq!(engagement.status, EngagementStatus::Failed);
    assert!(engagement.status_note.unwrap().contains("may have started anyway"));
    let approvals = world.actions().await.iter().filter(|a| *a == "plan_approved").count();
    assert_eq!(approvals, 1, "a retry reuses the approval");
}

#[tokio::test]
async fn findings_from_earlier_runs_in_the_workspace_are_left_out() {
    let world = World::new().await;
    let engagement = world.executing().await;
    let mut stack = MockStack::new();
    stack.expect_finding_files().returning(|_| {
        let file = |name: &str, hours: i64| WorkspaceFile {
            name: name.into(),
            text: format!("---\ntitle: {name}\nseverity: high\n---\n"),
            modified: Utc::now() + chrono::Duration::hours(hours),
        };
        Ok(vec![file("FIND-001.md", -5), file("FIND-002.md", 1)])
    });
    let mut api = idle_api();
    api.expect_findings().returning(|_| Err(AppError::Unreachable("down".into())));
    assert_eq!(world.service(api, stack).sync_findings(&engagement.id).await.unwrap(), 1);
    let found = crate::db::findings::search(&world.db, &Default::default()).await.unwrap();
    assert_eq!(found[0].title, "FIND-002.md");
}

/// Preflight only reads. The scope uses an address reserved for documentation,
/// so no real stack can be set up for it.
#[tokio::test]
#[ignore = "needs a running Decepticon stack"]
async fn live_gate_refuses_a_target_the_stack_is_not_set_up_for() {
    let (db, _dir) = testing::db().await;
    let scope = testing::scope(&db, "Documentation address", "192.0.2.1").await;
    let service = Service::new(
        db,
        Arc::new(crate::mcp::Client::new(crate::mcp::StdioCaller::launcher())),
        Arc::new(crate::stack::LocalStack::from_env()),
        Arc::new(MockGraphSource::new()),
        Arc::new(Recorder::default()),
        "alice".into(),
    );
    let report = service.preflight(&scope.id, ModelProfile::Eco).await.unwrap();
    assert!(!report.ready);
    let passed = |label: &str| report.checks.iter().find(|check| check.label.starts_with(label)).unwrap().passed;
    assert!(passed("Decepticon answers") && passed("Stack configuration"));
    assert!(!passed("Enforced scope"));
}
