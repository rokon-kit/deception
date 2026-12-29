// Written the way Decepticon's KGStore.record_observations writes.
CREATE (h:Host {key: '10.10.0.5', engagement: 'lab-one', label: 'web01', lastupdated: 1767000000}),
       (s:Service {key: '10.10.0.5:8080', engagement: 'lab-one', label: 'http 8080/tcp', lastupdated: 1767000000}),
       (v:Vulnerability {key: 'sqli-login', engagement: 'lab-one', label: 'SQL injection in login', severity: 'high', cwe: 'CWE-89', lastupdated: 1767000000}),
       (c:CVE {key: 'CVE-2024-0001', engagement: 'lab-one', label: 'CVE-2024-0001', lastupdated: 1767000000}),
       (h)-[:EXPOSES {engagement: 'lab-one', weight: 1.0}]->(s),
       (s)-[:HAS_VULN {engagement: 'lab-one', weight: 0.6}]->(v),
       (v)-[:INSTANCE_OF {engagement: 'lab-one', weight: 1.0}]->(c),
       (o:Host {key: '10.99.0.1', engagement: 'someone-else', label: 'other'}),
       (:Skill {name: 'catalog entry without an engagement'}),
       (h)-[:HOSTS]->(o);
