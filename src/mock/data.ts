/** Invented data for demo mode, stories and end-to-end tests. */
import type { AttackGraph } from "@/bindings/AttackGraph";
import type { Engagement } from "@/bindings/Engagement";
import type { Finding } from "@/bindings/Finding";
import type { PlanContent } from "@/bindings/PlanContent";
import type { Scope } from "@/bindings/Scope";

const DAY = 86_400_000;
export const daysAgo = (days: number, minutes = 0) => new Date(Date.now() - days * DAY + minutes * 60_000).toISOString();

export const scopes: Scope[] = [
  {
    id: "scope-lab",
    name: "Training lab",
    target: "10.20.0.0/24",
    target_kind: "cidr",
    environment: "lab",
    authorization_ref: "Internal lab, approved by the security lead (SEC-101)",
    added_by: "demo",
    date_added: daysAgo(40),
    active: true,
  },
  {
    id: "scope-billing",
    name: "Billing staging",
    target: "billing.staging.example.com",
    target_kind: "domain",
    environment: "staging",
    authorization_ref: "Statement of work 2026-014, signed 3 November",
    added_by: "demo",
    date_added: daysAgo(31),
    active: true,
  },
  {
    id: "scope-portal",
    name: "Customer portal",
    target: "portal.example.com",
    target_kind: "domain",
    environment: "production",
    authorization_ref: "Change request CR-2291",
    added_by: "demo",
    date_added: daysAgo(12),
    active: true,
  },
  {
    id: "scope-old",
    name: "Old intranet",
    target: "10.9.0.7",
    target_kind: "ip",
    environment: "production",
    authorization_ref: "Statement of work 2025-088, expired",
    added_by: "demo",
    date_added: daysAgo(200),
    active: false,
  },
];

export function engagement(patch: Partial<Engagement> & Pick<Engagement, "id" | "status">): Engagement {
  return {
    scope_id: "scope-billing",
    scope_name: "Billing staging",
    target: "billing.staging.example.com",
    environment: "staging",
    authorization_ref: "Statement of work 2026-014, signed 3 November",
    decepticon_name: "demo-workspace",
    goal: "Find out whether someone without an account can read other customers' invoices.",
    model_profile: "eco",
    scan_mode: "standard",
    status_note: null,
    planning_thread_id: "plan-thread",
    execution_thread_id: null,
    created_at: daysAgo(0),
    execution_started_at: null,
    finished_at: null,
    ...patch,
  };
}

export const pastEngagements: Engagement[] = [
  engagement({
    id: "past-billing",
    status: "completed",
    execution_thread_id: "t1",
    created_at: daysAgo(6),
    execution_started_at: daysAgo(6, 20),
    finished_at: daysAgo(6, 95),
  }),
  engagement({
    id: "past-lab",
    scope_id: "scope-lab",
    scope_name: "Training lab",
    target: "10.20.0.0/24",
    environment: "lab",
    goal: "Map the lab network and check it for default credentials.",
    status: "completed",
    execution_thread_id: "t2",
    created_at: daysAgo(19),
    execution_started_at: daysAgo(19, 15),
    finished_at: daysAgo(19, 160),
  }),
];

export function finding(patch: Partial<Finding> & Pick<Finding, "id" | "title" | "severity">): Finding {
  return {
    engagement_id: "past-billing",
    engagement_name: "Billing staging",
    source: "workspace",
    kind: "Finding",
    asset: "https://billing.staging.example.com",
    description: "",
    evidence: "",
    remediation: "",
    cwe: "",
    cve: "",
    verification: "verified",
    first_seen: daysAgo(6, 40),
    last_seen: daysAgo(6, 40),
    ...patch,
  };
}

const lab = { engagement_id: "past-lab", engagement_name: "Training lab", first_seen: daysAgo(19, 60), last_seen: daysAgo(19, 60) };

export const findings: Finding[] = [
  finding({
    id: "f1",
    title: "Invoices of other customers can be read by changing the number in the URL",
    severity: "critical",
    asset: "https://billing.staging.example.com/api/invoices/{id}",
    description: "The invoice endpoint checks that the caller is signed in, but not that the invoice belongs to them.",
    evidence: "$ curl -s -H 'Cookie: session=<customer A>' https://billing.staging.example.com/api/invoices/1042\n{\"id\": 1042, \"customer\": \"B\", \"total\": \"318.20\"}",
    remediation: "Look up invoices by both invoice number and the signed-in customer. Return 404 when they do not match.",
    cwe: "CWE-639",
  }),
  finding({
    id: "f2",
    title: "Password reset links stay valid after use",
    severity: "high",
    asset: "https://billing.staging.example.com/reset",
    description: "A reset token can be used again for 24 hours after the password was changed.",
    remediation: "Delete the token when it is used, and shorten its lifetime to 30 minutes.",
    cwe: "CWE-640",
  }),
  finding({ id: "f3", title: "Session cookie is missing the SameSite attribute", severity: "low", cwe: "CWE-1275", first_seen: daysAgo(5, 10) }),
  finding({ id: "f4", title: "Error pages show the framework version", severity: "low", cwe: "CWE-209", first_seen: daysAgo(5, 12) }),
  finding({
    ...lab,
    id: "f5",
    title: "Database accepts its default password",
    severity: "critical",
    asset: "10.20.0.14:5432",
    description: "PostgreSQL on this host accepts the user postgres with the password postgres.",
    remediation: "Set a new password and only allow connections from the application server.",
    cwe: "CWE-1392",
  }),
  finding({ ...lab, id: "f6", title: "Outdated Apache with a known path traversal", severity: "high", asset: "10.20.0.11:80", cve: "CVE-2021-41773", source: "neo4j", verification: "unverified" }),
  finding({ ...lab, id: "f7", title: "File server allows anonymous read access", severity: "medium", asset: "10.20.0.12:445", cwe: "CWE-284" }),
  finding({ ...lab, id: "f8", title: "Self-signed certificate on the admin page", severity: "medium", asset: "10.20.0.11:8443", cwe: "CWE-295", first_seen: daysAgo(18, 5) }),
];

export const graph: AttackGraph = {
  nodes: [
    { id: "Host:web", kind: "Host", label: "10.20.0.11", severity: null },
    { id: "Host:files", kind: "Host", label: "10.20.0.12", severity: null },
    { id: "Host:db", kind: "Host", label: "10.20.0.14", severity: null },
    { id: "Service:80", kind: "Service", label: "http 80/tcp", severity: null },
    { id: "Service:8443", kind: "Service", label: "https 8443/tcp", severity: null },
    { id: "Service:445", kind: "Service", label: "smb 445/tcp", severity: null },
    { id: "Service:5432", kind: "Service", label: "postgresql 5432/tcp", severity: null },
    { id: "Vulnerability:traversal", kind: "Vulnerability", label: "Path traversal in Apache", severity: "high" },
    { id: "Vulnerability:cert", kind: "Misconfiguration", label: "Self-signed certificate", severity: "medium" },
    { id: "Vulnerability:anon", kind: "Misconfiguration", label: "Anonymous file access", severity: "medium" },
    { id: "Vulnerability:default", kind: "Vulnerability", label: "Default database password", severity: "critical" },
    { id: "CVE:41773", kind: "CVE", label: "CVE-2021-41773", severity: "high" },
    { id: "Technology:apache", kind: "Technology", label: "Apache 2.4.49", severity: null },
  ],
  edges: [
    { source: "Host:web", target: "Service:80", kind: "EXPOSES" },
    { source: "Host:web", target: "Service:8443", kind: "EXPOSES" },
    { source: "Host:files", target: "Service:445", kind: "EXPOSES" },
    { source: "Host:db", target: "Service:5432", kind: "EXPOSES" },
    { source: "Service:80", target: "Vulnerability:traversal", kind: "HAS_VULN" },
    { source: "Service:8443", target: "Vulnerability:cert", kind: "HAS_VULN" },
    { source: "Service:445", target: "Vulnerability:anon", kind: "HAS_VULN" },
    { source: "Service:5432", target: "Vulnerability:default", kind: "HAS_VULN" },
    { source: "Vulnerability:traversal", target: "CVE:41773", kind: "INSTANCE_OF" },
    { source: "Service:80", target: "Technology:apache", kind: "RUNS" },
  ],
};

export function planContent(target: string, revision: number): PlanContent {
  const change = revision > 1 ? "\n\nChanged in this revision: your latest message was taken into account." : "";
  const document = (name: string, content: unknown) => ({ name, content, from_this_run: name !== "roe.json" });
  return {
    narrative:
      `We will test ${target} the way an outsider without an account would. We start by listing what is reachable, then ` +
      "check sign-in, password reset and access to other customers' data.\n\nThe main risk is extra load on the server, so " +
      `requests are limited to five per second. Denial of service and social engineering are excluded.${change}`,
    documents: [
      document("roe.json", {
        engagement_name: "demo-workspace",
        machine_enforcement: { in_scope: [target], out_of_scope: ["status.example.com"] },
        prohibited_actions: ["Denial of service", "Social engineering"],
      }),
      document("conops.json", {
        objective: "Decide whether an outsider can reach customer data.",
        phases: [
          { name: "Recon", activity: "List reachable pages, services and versions" },
          { name: "Initial access", activity: "Test sign-in, password reset and object access" },
          { name: "Reporting", activity: "Write up each finding with evidence and a fix" },
        ],
        rate_limit_per_second: 5,
      }),
      document("threat-profile.json", { actor: "Opportunistic criminal", skill: "Moderate", motivation: "Selling customer data" }),
      document("contact.json", { primary: "Security lead", escalation: "On-call engineer" }),
      document("data-handling.json", { store_customer_data: false, evidence: "Redacted before it is saved" }),
      document("abort.json", { stop_when: ["The service stops responding", "Real customer data appears", "A contact asks to stop"] }),
      document("cleanup.json", { remove: ["Test accounts", "Uploaded files"] }),
    ],
    published: true,
  };
}
