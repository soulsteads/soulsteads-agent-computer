# Team and worker metadata design (proposal)

**Not a shipped multiuser feature.** This note and the C1 test-only Rust
fixture do not introduce a service, route, database, engine permission,
remote access, provisioning, or a new product mode.

## Current authority and boundaries

At the v0.2.0 tag (`15484ef3a8f7f6e208339c03a30ae6483129a990`) and the
main source surveyed at `5c5348ffaea31322fbd73ba95551edbf547e93dd`, the
source and Cargo manifest/lockfile are identical. Current behavior is an
operator-local CLI with explicitly assigned workspace capabilities, not a
tenant service.

| Existing source | Authority and semantics to preserve |
| --- | --- |
| `src/main.rs`, `src/runtime.rs` | A local operator selects a named workspace, pinned local image, and rootless engine. Names and enrolled labels identify the container and volume within that operator's runtime; existing start/stop/status recheck ownership. |
| `src/mcp.rs` | Stdio MCP is bound to one selected workspace; execution, browser, one artifact and one job receipt are separate explicit grants. A local operator owns the process lifecycle and may use the CLI directly. |
| `src/browser_session.rs`, `src/browser_web.rs` | One bounded Chromium session uses a private DevTools pipe. The optional local Podman viewer uses an ephemeral loopback listener, exact host/origin and private access key. Manual control is coordinated with the agent and correlated to current control epoch and active tab. |
| `src/job_receipt.rs` | A private operator-selected directory reserves the runtime/workspace/job identity durably before dispatch. An observed runtime exit is recorded separately. Unknown outcome is not evidence of execution, success, or permission to retry. |
| `src/artifact.rs` | Explicitly selected bounded workspace files are separate from job and browser metadata. Import is no-clobber; successful read/export does not establish review or artifact correctness. |
| `src/microvm.rs` | Experimental foreground Linux x86_64 KVM is an operator-only preview with owned private bundle, disk lock and optional private browser socket. There is no fallback to software emulation or general tenant provisioning. |

Container labels, local receipt directories, process-local semaphores and
a browser access key are not independent tenant identity. Processes with
the same OS identity and authority over the same runtime or host resources
are not isolated by a shared metadata database. Do not treat a workspace
label, a team ID in a request, or possession of a metadata receipt as an
engine or browser authority.

## Intended boundary for a future team deployment

1. A trusted host administrator provisions each worker's execution boundary
   separately. Define the operating-system identity, rootless engine
   ownership, private runtime state and socket custody, storage ownership,
   and allowed workload policy before registering a worker. KVM bundles and
   browser channels require equivalent dedicated custody. Do not share an
   engine socket or host identity among mutually untrusted workers.
2. The metadata authority authenticates an enrolled human or workload
   identity independently from runtime provisioning. A server-bound
   composite team/workspace identity and principal grant, not an
   unverified request field, determines the read scope. A runtime
   generation associates that workspace with one verified provisioning
   epoch; it is not the operating-system UID or an arbitrary engine name.
3. Start with SQLite-backed metadata by default in a private service-owned
   location; make an optional PostgreSQL repository a later contract
   implementation. Database roles and scoped queries protect metadata
   authority only. They do not isolate same-UID processes or substitute for
   OS/runtime custody. A shared database server must give each product a
   constrained principal and separately scoped schema; do not let normal
   runtime credentials change membership, migrations, or schema ownership.
4. The worker owns the effect boundary. A future dispatch protocol needs
   authenticated worker identity, current grant and exact runtime generation,
   unique receipt correlation, durable no-replay reservation and
   independently observed outcome. Unknown outcome remains unknown;
   retry or reconciliation is a separate, explicitly authorized decision.
   Database changes alone cannot prove an external command ran or did not
   run, nor can revocation retroactively stop already-started work.
5. Viewer grants first authorize **metadata status only**. Actual frames,
   local-file access, agent actions and manual control each need their own
   grants and runtime-side verification. The existing manual epoch and
   active-tab check remain necessary; any future shared viewer also needs
   explicit session/runtime generation and revocation checked before each
   operation (including queued or reconnecting controls). A new grant
   must not recover an old control token.
6. Personal single-operator installations remain a supported standalone
   path. Do not require a network metadata service, PostgreSQL, new OS
   identities or privileged setup for the existing local preview.

## C1: metadata-only readback fixture

The checked-in `src/team_metadata.rs` is compiled only by tests.
It uses in-memory maps and synthetic numeric identities, not a SQL backend.
The fixture host supplies verified identity and synthetic observations.
The modeled scope is an exact catalog instance, team/workspace, runtime
generation, principal, role and grant revision, checked at every read or
receipt observation. A receipt additionally binds the exact worker, grant
revision and job identity. Reservation is unique within a runtime generation;
an exit is recorded once and conveys only the observed code.

The tests exercise:

- Identical numeric names in two teams and an independent catalog: correctly
  scoped positive reads and independent synthetic outcomes; cross-scope
  observations and reads are denied.
- Viewer cannot reserve or record exits; another worker cannot read or
  complete a peer's receipt. A viewer's readback is metadata only and
  represents no actual browser authorization.
- Revocation and fresh grant invalidate old scopes; a new worker grant
  does not silently restore authority over an old pending receipt. A new
  explicitly reserved job can complete, while the historical one remains
  unknown. Revoked viewer scopes remain unusable after enrollment.
- Rotation creates a new explicit runtime generation with no implicit
  grants; old scope and old receipt cannot be transferred to the new
  generation, even if the synthetic numerical job ID matches. Old state
  remains separate and unmodified.

Run the scoped tests with
`cargo test --locked --bin agent-computer team_metadata`. No real files,
engine, socket, browser, credentials, network or job dispatch are used
by this fixture. The fixture does not establish concurrent transaction
behavior, durable storage, OS isolation or live worker identity.

## Next qualification slices (not implemented)

- **C2, SQLite metadata:** explicit opt-in private synthetic database,
  composite foreign keys, durable unique reservation metadata, revision
  transactions with compare-and-swap, workspace generations, sanitized
  readback, concurrent revocation and reservation, backup/restore and
  stale generation controls. Reuse existing host-side receipt semantics;
  do not replace them or move actual workspace files into the database.
- **C3, separate worker custody:** introduce authenticated worker
  registration only after independently reviewed distinct OS identities,
  owned engine/socket/bundle/storage boundaries and isolation acceptance
  tests on disposable owned hosts. Revalidate physical runtime identity
  at each authorized handoff; no automatic cross-worker dispatch.
- **C4, read-only operator console:** role- and generation-scoped status,
  clear unknown/observed-exit wording, explicit revoke/reenroll and worker
  reconciliation. Confirm stale grants cannot operate; actual viewer
  controls and artifacts remain separately scoped and reviewed.
- **C5, optional PostgreSQL:** the same metadata contract and fixture
  acceptance tests with a constrained database principal, transactional
  compare-and-swap, restart/restore, and independent product schema
  separation. SQLite remains the out-of-box default.

None of these later slices is a claim of shipped team or remote computer
support. Production deployment and any broader viewer access require
separate qualification.
