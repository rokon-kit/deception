-- Approved scopes: the only place a target may enter the application.
CREATE TABLE approved_scopes (
    id                TEXT PRIMARY KEY NOT NULL,
    name              TEXT NOT NULL UNIQUE COLLATE NOCASE CHECK (length(trim(name)) > 0),
    target            TEXT NOT NULL CHECK (length(trim(target)) > 0),
    target_kind       TEXT NOT NULL CHECK (target_kind IN ('ip', 'cidr', 'domain', 'wildcard')),
    environment       TEXT NOT NULL CHECK (environment IN ('production', 'staging', 'development', 'lab')),
    authorization_ref TEXT NOT NULL CHECK (length(trim(authorization_ref)) > 0),
    added_by          TEXT NOT NULL,
    date_added        TEXT NOT NULL,
    active            INTEGER NOT NULL DEFAULT 1 CHECK (active IN (0, 1))
);

-- Scope columns are copied onto the engagement so that later edits to a scope
-- can never rewrite what a past engagement was authorized to do.
CREATE TABLE engagements (
    id                   TEXT PRIMARY KEY NOT NULL,
    scope_id             TEXT NOT NULL REFERENCES approved_scopes (id) ON DELETE RESTRICT,
    scope_name           TEXT NOT NULL,
    target               TEXT NOT NULL,
    environment          TEXT NOT NULL,
    authorization_ref    TEXT NOT NULL,
    decepticon_name      TEXT NOT NULL,
    goal                 TEXT NOT NULL,
    model_profile        TEXT NOT NULL CHECK (model_profile IN ('eco', 'max', 'test')),
    scan_mode            TEXT NOT NULL CHECK (scan_mode IN ('quick', 'standard', 'deep')),
    status               TEXT NOT NULL CHECK (status IN (
                             'planning', 'plan_input', 'plan_ready', 'rejected',
                             'executing', 'paused', 'completed', 'failed', 'stopped')),
    status_note          TEXT,
    planning_thread_id   TEXT,
    execution_thread_id  TEXT,
    created_at           TEXT NOT NULL,
    execution_started_at TEXT,
    finished_at          TEXT
);
CREATE INDEX engagements_by_status ON engagements (status);
CREATE INDEX engagements_by_created ON engagements (created_at);

CREATE TABLE plans (
    id            TEXT PRIMARY KEY NOT NULL,
    engagement_id TEXT NOT NULL REFERENCES engagements (id) ON DELETE RESTRICT,
    revision      INTEGER NOT NULL,
    digest        TEXT NOT NULL,
    content       TEXT NOT NULL,
    created_at    TEXT NOT NULL,
    UNIQUE (engagement_id, revision)
);

CREATE TABLE plan_approvals (
    id            TEXT PRIMARY KEY NOT NULL,
    engagement_id TEXT NOT NULL REFERENCES engagements (id) ON DELETE RESTRICT,
    plan_id       TEXT NOT NULL REFERENCES plans (id) ON DELETE RESTRICT,
    plan_digest   TEXT NOT NULL,
    approved_by   TEXT NOT NULL,
    statement     TEXT NOT NULL,
    approved_at   TEXT NOT NULL,
    UNIQUE (engagement_id, plan_digest)
);

-- The plan-review gate, enforced by the database as well as by the service
-- layer. A bug in the Rust code still cannot move an engagement into an
-- execution state unless its newest plan has been approved.
CREATE TRIGGER engagements_begin_in_planning
BEFORE INSERT ON engagements
WHEN NEW.status <> 'planning'
BEGIN
    SELECT RAISE(ABORT, 'an engagement must begin in planning');
END;

CREATE TRIGGER engagements_need_plan_approval
BEFORE UPDATE OF status ON engagements
WHEN NEW.status IN ('executing', 'paused', 'completed')
 AND NOT EXISTS (
    SELECT 1
      FROM plan_approvals a
      JOIN plans p ON p.id = a.plan_id
     WHERE a.engagement_id = NEW.id
       AND p.revision = (SELECT MAX(revision) FROM plans WHERE engagement_id = NEW.id)
 )
BEGIN
    SELECT RAISE(ABORT, 'execution requires approval of the current plan');
END;

CREATE TRIGGER engagements_scope_is_fixed
BEFORE UPDATE OF scope_id, scope_name, target, environment, authorization_ref ON engagements
BEGIN
    SELECT RAISE(ABORT, 'the scope of an engagement cannot change');
END;

CREATE TRIGGER plan_approvals_match_plan
BEFORE INSERT ON plan_approvals
WHEN NOT EXISTS (
    SELECT 1 FROM plans p
     WHERE p.id = NEW.plan_id
       AND p.engagement_id = NEW.engagement_id
       AND p.digest = NEW.plan_digest
       AND p.revision = (SELECT MAX(revision) FROM plans WHERE engagement_id = NEW.engagement_id)
)
BEGIN
    SELECT RAISE(ABORT, 'approval does not match the current plan');
END;

CREATE TRIGGER plan_approvals_no_update BEFORE UPDATE ON plan_approvals
BEGIN SELECT RAISE(ABORT, 'plan approvals are append-only'); END;
CREATE TRIGGER plan_approvals_no_delete BEFORE DELETE ON plan_approvals
BEGIN SELECT RAISE(ABORT, 'plan approvals are append-only'); END;
CREATE TRIGGER plans_no_update BEFORE UPDATE ON plans
BEGIN SELECT RAISE(ABORT, 'plans are append-only'); END;
CREATE TRIGGER plans_no_delete BEFORE DELETE ON plans
BEGIN SELECT RAISE(ABORT, 'plans are append-only'); END;

-- Append-only, hash-chained audit log.
CREATE TABLE audit_log (
    seq           INTEGER PRIMARY KEY AUTOINCREMENT,
    at            TEXT NOT NULL,
    actor         TEXT NOT NULL,
    action        TEXT NOT NULL,
    engagement_id TEXT,
    scope_id      TEXT,
    summary       TEXT NOT NULL,
    detail        TEXT NOT NULL,
    prev_hash     TEXT NOT NULL,
    hash          TEXT NOT NULL UNIQUE
);
CREATE INDEX audit_by_engagement ON audit_log (engagement_id);
CREATE TRIGGER audit_log_no_update BEFORE UPDATE ON audit_log
BEGIN SELECT RAISE(ABORT, 'the audit log is append-only'); END;
CREATE TRIGGER audit_log_no_delete BEFORE DELETE ON audit_log
BEGIN SELECT RAISE(ABORT, 'the audit log is append-only'); END;

CREATE TABLE transcript_entries (
    engagement_id TEXT NOT NULL REFERENCES engagements (id) ON DELETE RESTRICT,
    phase         TEXT NOT NULL CHECK (phase IN ('planning', 'execution')),
    idx           INTEGER NOT NULL,
    role          TEXT NOT NULL,
    text          TEXT NOT NULL,
    tool_calls    TEXT NOT NULL,
    name          TEXT,
    seen_at       TEXT NOT NULL,
    PRIMARY KEY (engagement_id, phase, idx)
);

CREATE TABLE findings (
    rowid         INTEGER PRIMARY KEY,
    id            TEXT NOT NULL UNIQUE,
    engagement_id TEXT NOT NULL REFERENCES engagements (id) ON DELETE RESTRICT,
    source        TEXT NOT NULL CHECK (source IN ('workspace', 'neo4j', 'mcp')),
    source_key    TEXT NOT NULL,
    title         TEXT NOT NULL,
    severity      TEXT NOT NULL CHECK (severity IN ('critical', 'high', 'medium', 'low', 'info')),
    kind          TEXT NOT NULL,
    asset         TEXT NOT NULL DEFAULT '',
    description   TEXT NOT NULL DEFAULT '',
    evidence      TEXT NOT NULL DEFAULT '',
    remediation   TEXT NOT NULL DEFAULT '',
    cwe           TEXT NOT NULL DEFAULT '',
    cve           TEXT NOT NULL DEFAULT '',
    verification  TEXT NOT NULL DEFAULT 'unverified',
    first_seen    TEXT NOT NULL,
    last_seen     TEXT NOT NULL,
    UNIQUE (engagement_id, source, source_key)
);
CREATE INDEX findings_by_severity ON findings (severity);

CREATE VIRTUAL TABLE findings_fts USING fts5 (
    title, asset, description, evidence, remediation, cwe, cve,
    content = 'findings', content_rowid = 'rowid'
);
CREATE TRIGGER findings_fts_insert AFTER INSERT ON findings BEGIN
    INSERT INTO findings_fts (rowid, title, asset, description, evidence, remediation, cwe, cve)
    VALUES (NEW.rowid, NEW.title, NEW.asset, NEW.description, NEW.evidence, NEW.remediation, NEW.cwe, NEW.cve);
END;
CREATE TRIGGER findings_fts_delete AFTER DELETE ON findings BEGIN
    INSERT INTO findings_fts (findings_fts, rowid, title, asset, description, evidence, remediation, cwe, cve)
    VALUES ('delete', OLD.rowid, OLD.title, OLD.asset, OLD.description, OLD.evidence, OLD.remediation, OLD.cwe, OLD.cve);
END;
CREATE TRIGGER findings_fts_update AFTER UPDATE ON findings BEGIN
    INSERT INTO findings_fts (findings_fts, rowid, title, asset, description, evidence, remediation, cwe, cve)
    VALUES ('delete', OLD.rowid, OLD.title, OLD.asset, OLD.description, OLD.evidence, OLD.remediation, OLD.cwe, OLD.cve);
    INSERT INTO findings_fts (rowid, title, asset, description, evidence, remediation, cwe, cve)
    VALUES (NEW.rowid, NEW.title, NEW.asset, NEW.description, NEW.evidence, NEW.remediation, NEW.cwe, NEW.cve);
END;

-- Last graph read from Neo4j, so past engagements stay viewable offline.
CREATE TABLE graph_snapshots (
    engagement_id TEXT PRIMARY KEY NOT NULL REFERENCES engagements (id) ON DELETE RESTRICT,
    graph         TEXT NOT NULL,
    captured_at   TEXT NOT NULL
);

CREATE TABLE settings (
    key   TEXT PRIMARY KEY NOT NULL,
    value TEXT NOT NULL
);
