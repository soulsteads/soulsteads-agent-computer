//! C1: a synthetic metadata-only team catalog, compiled only in tests.
//! No engine, socket, process, file, viewer, MCP, or credentials are involved.
//! The fixture host supplies already-verified identities and observations;
//! none of this module authenticates or authorizes real runtime actions.

use std::{collections::BTreeMap, sync::Arc};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Team(u64);
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Workspace(u64);
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Principal(u64);
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Job(u64);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct WorkspaceKey(Team, Workspace);
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct RuntimeKey(WorkspaceKey, u64);
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct JobKey(RuntimeKey, Job);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Role {
    Worker,
    Viewer,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Failure {
    Denied,
    Stale,
    AlreadyReserved,
    Exhausted,
}
type Result<T> = std::result::Result<T, Failure>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Grant {
    revision: u64,
    role: Role,
    active: bool,
}

// Non-wire snapshot of a fixture-verified identity and scoped grant.
// Revision and runtime generation are rechecked before every observation.
#[derive(Clone)]
struct Scope {
    catalog: Arc<()>,
    runtime: RuntimeKey,
    principal: Principal,
    grant: Grant,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Status {
    NotReserved,
    OutcomeUnknown,
    RuntimeExited(u8),
}

// Only the metadata correlation for an already-observed reservation.
// It is not a permission to execute, replay, access files, or control a viewer.
#[derive(Debug)]
struct Receipt {
    catalog: Arc<()>,
    key: JobKey,
    worker: Principal,
    grant_revision: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct JobRecord {
    worker: Principal,
    grant_revision: u64,
    status: Status,
}

struct Catalog {
    origin: Arc<()>,
    generations: BTreeMap<WorkspaceKey, u64>,
    grants: BTreeMap<(RuntimeKey, Principal), Grant>,
    jobs: BTreeMap<JobKey, JobRecord>,
}

impl Catalog {
    fn new() -> Self {
        Self {
            origin: Arc::new(()),
            generations: BTreeMap::new(),
            grants: BTreeMap::new(),
            jobs: BTreeMap::new(),
        }
    }

    // Provisioning, generation changes and grants in C1 are fixture-host-only.
    fn register(&mut self, key: WorkspaceKey) -> Result<RuntimeKey> {
        if self.generations.contains_key(&key) {
            return Err(Failure::Denied);
        }
        self.generations.insert(key, 1);
        Ok(RuntimeKey(key, 1))
    }

    fn current(&self, key: WorkspaceKey) -> Result<RuntimeKey> {
        self.generations
            .get(&key)
            .map(|generation| RuntimeKey(key, *generation))
            .ok_or(Failure::Denied)
    }

    fn rotate(&mut self, expected: RuntimeKey) -> Result<RuntimeKey> {
        if self.current(expected.0)? != expected {
            return Err(Failure::Stale);
        }
        let generation = expected.1.checked_add(1).ok_or(Failure::Exhausted)?;
        // Historical receipts are not reassigned. The new runtime generation
        // begins with no grants; the fixture host must explicitly enroll again.
        self.generations.insert(expected.0, generation);
        Ok(RuntimeKey(expected.0, generation))
    }

    fn grant(
        &mut self,
        runtime: RuntimeKey,
        principal: Principal,
        expected: Option<u64>,
        role: Role,
        active: bool,
    ) -> Result<u64> {
        if self.current(runtime.0)? != runtime {
            return Err(Failure::Stale);
        }
        let key = (runtime, principal);
        let prior = self.grants.get(&key).map(|g| g.revision);
        if prior != expected {
            return Err(Failure::Stale);
        }
        if prior.is_none() && !active {
            return Err(Failure::Denied);
        }
        let revision = prior
            .unwrap_or(0)
            .checked_add(1)
            .ok_or(Failure::Exhausted)?;
        self.grants.insert(
            key,
            Grant {
                revision,
                role,
                active,
            },
        );
        Ok(revision)
    }

    fn admit(&self, runtime: RuntimeKey, principal: Principal) -> Result<Scope> {
        if self.current(runtime.0)? != runtime {
            return Err(Failure::Stale);
        }
        let grant = self
            .grants
            .get(&(runtime, principal))
            .filter(|grant| grant.active)
            .copied()
            .ok_or(Failure::Denied)?;
        Ok(Scope {
            catalog: self.origin.clone(),
            runtime,
            principal,
            grant,
        })
    }

    fn verify(&self, scope: &Scope, requested: RuntimeKey) -> Result<()> {
        if !Arc::ptr_eq(&self.origin, &scope.catalog) || scope.runtime != requested {
            return Err(Failure::Denied);
        }
        if self.current(requested.0)? != requested {
            return Err(Failure::Stale);
        }
        if self.grants.get(&(requested, scope.principal)) != Some(&scope.grant)
            || !scope.grant.active
        {
            return Err(Failure::Stale);
        }
        Ok(())
    }

    fn read(&self, scope: &Scope, requested: RuntimeKey, job: Job) -> Result<Status> {
        self.verify(scope, requested)?;
        // Viewers only see the explicitly granted workspace's metadata.
        // Workers see their own receipts; another worker's job is indistinguishable
        // from no reservation to them.
        Ok(self
            .jobs
            .get(&JobKey(requested, job))
            .filter(|record| scope.grant.role == Role::Viewer || record.worker == scope.principal)
            .map_or(Status::NotReserved, |record| record.status))
    }

    fn reserve(&mut self, scope: &Scope, requested: RuntimeKey, job: Job) -> Result<Receipt> {
        self.verify(scope, requested)?;
        if scope.grant.role != Role::Worker {
            return Err(Failure::Denied);
        }
        let key = JobKey(requested, job);
        if self.jobs.contains_key(&key) {
            return Err(Failure::AlreadyReserved);
        }
        self.jobs.insert(
            key,
            JobRecord {
                worker: scope.principal,
                grant_revision: scope.grant.revision,
                status: Status::OutcomeUnknown,
            },
        );
        Ok(Receipt {
            catalog: self.origin.clone(),
            key,
            worker: scope.principal,
            grant_revision: scope.grant.revision,
        })
    }

    // Test-only host observation. A real worker report must be independently
    // bound to the provisioned runtime and actual observed exit; do not expose
    // this signature as a client API or infer success from the exit receipt.
    fn observe_exit(&mut self, scope: &Scope, receipt: &Receipt, code: u8) -> Result<()> {
        self.verify(scope, receipt.key.0)?;
        if !Arc::ptr_eq(&self.origin, &receipt.catalog)
            || scope.grant.role != Role::Worker
            || scope.principal != receipt.worker
            || scope.grant.revision != receipt.grant_revision
        {
            return Err(Failure::Denied);
        }
        let record = self.jobs.get_mut(&receipt.key).ok_or(Failure::Denied)?;
        if record.worker != receipt.worker
            || record.grant_revision != receipt.grant_revision
            || record.status != Status::OutcomeUnknown
        {
            return Err(Failure::Denied);
        }
        record.status = Status::RuntimeExited(code);
        Ok(())
    }
}

fn setup() -> (Catalog, RuntimeKey, RuntimeKey) {
    let mut catalog = Catalog::new();
    let a = catalog
        .register(WorkspaceKey(Team(1), Workspace(1)))
        .unwrap();
    let b = catalog
        .register(WorkspaceKey(Team(2), Workspace(1)))
        .unwrap();
    for key in [a, b] {
        catalog
            .grant(key, Principal(1), None, Role::Worker, true)
            .unwrap();
        catalog
            .grant(key, Principal(2), None, Role::Viewer, true)
            .unwrap();
    }
    (catalog, a, b)
}

#[test]
fn same_named_team_workspaces_keep_receipts_separate() {
    let (mut c, a, b) = setup();
    let wa = c.admit(a, Principal(1)).unwrap();
    let wb = c.admit(b, Principal(1)).unwrap();
    let va = c.admit(a, Principal(2)).unwrap();
    let vb = c.admit(b, Principal(2)).unwrap();
    let ra = c.reserve(&wa, a, Job(1)).unwrap();
    let rb = c.reserve(&wb, b, Job(1)).unwrap();
    c.observe_exit(&wa, &ra, 0).unwrap();
    assert_eq!(c.read(&va, a, Job(1)), Ok(Status::RuntimeExited(0)));
    assert_eq!(c.read(&vb, b, Job(1)), Ok(Status::OutcomeUnknown));
    assert_eq!(c.read(&va, b, Job(1)), Err(Failure::Denied));
    assert_eq!(c.observe_exit(&wa, &rb, 1), Err(Failure::Denied));
    let (mut other, same_a, _) = setup();
    let foreign = other.admit(same_a, Principal(1)).unwrap();
    let foreign_receipt = other.reserve(&foreign, same_a, Job(1)).unwrap();
    assert_eq!(c.read(&foreign, a, Job(1)), Err(Failure::Denied));
    assert_eq!(other.observe_exit(&foreign, &ra, 1), Err(Failure::Denied));
    assert_eq!(
        c.observe_exit(&wa, &foreign_receipt, 1),
        Err(Failure::Denied)
    );
    assert_eq!(c.read(&vb, b, Job(1)), Ok(Status::OutcomeUnknown));
    other.observe_exit(&foreign, &foreign_receipt, 2).unwrap();
    c.observe_exit(&wb, &rb, 3).unwrap();
    assert_eq!(c.read(&vb, b, Job(1)), Ok(Status::RuntimeExited(3)));
}

#[test]
fn viewer_cannot_observe_exit_or_reserve_and_worker_only_reads_own() {
    let (mut c, a, _) = setup();
    c.grant(a, Principal(3), None, Role::Worker, true).unwrap();
    let worker = c.admit(a, Principal(1)).unwrap();
    let viewer = c.admit(a, Principal(2)).unwrap();
    let peer = c.admit(a, Principal(3)).unwrap();
    let receipt = c.reserve(&worker, a, Job(1)).unwrap();
    let before = c.jobs.clone();
    assert_eq!(c.reserve(&viewer, a, Job(2)).unwrap_err(), Failure::Denied);
    assert_eq!(c.observe_exit(&viewer, &receipt, 0), Err(Failure::Denied));
    assert_eq!(c.observe_exit(&peer, &receipt, 0), Err(Failure::Denied));
    assert_eq!(c.read(&peer, a, Job(1)), Ok(Status::NotReserved));
    assert_eq!(c.jobs, before);
    assert_eq!(c.read(&viewer, a, Job(1)), Ok(Status::OutcomeUnknown));
    c.observe_exit(&worker, &receipt, 7).unwrap();
    assert_eq!(c.observe_exit(&worker, &receipt, 0), Err(Failure::Denied));
    assert_eq!(c.read(&viewer, a, Job(1)), Ok(Status::RuntimeExited(7)));
}

#[test]
fn revoke_and_regrant_does_not_restore_pending_receipt_authority() {
    let (mut c, a, _) = setup();
    let worker = c.admit(a, Principal(1)).unwrap();
    let viewer = c.admit(a, Principal(2)).unwrap();
    let pending = c.reserve(&worker, a, Job(1)).unwrap();
    let revoked = c
        .grant(a, Principal(1), Some(1), Role::Worker, false)
        .unwrap();
    assert!(matches!(c.admit(a, Principal(1)), Err(Failure::Denied)));
    assert_eq!(c.observe_exit(&worker, &pending, 0), Err(Failure::Stale));
    assert_eq!(c.read(&worker, a, Job(1)), Err(Failure::Stale));
    c.grant(a, Principal(1), Some(revoked), Role::Worker, true)
        .unwrap();
    let fresh = c.admit(a, Principal(1)).unwrap();
    assert_eq!(c.observe_exit(&fresh, &pending, 0), Err(Failure::Denied));
    assert_eq!(
        c.reserve(&fresh, a, Job(1)).unwrap_err(),
        Failure::AlreadyReserved
    );
    assert_eq!(c.read(&viewer, a, Job(1)), Ok(Status::OutcomeUnknown));
    let new = c.reserve(&fresh, a, Job(2)).unwrap();
    c.observe_exit(&fresh, &new, 0).unwrap();
    c.grant(a, Principal(2), Some(1), Role::Viewer, false)
        .unwrap();
    assert_eq!(c.read(&viewer, a, Job(2)), Err(Failure::Stale));
    c.grant(a, Principal(2), Some(2), Role::Viewer, true)
        .unwrap();
    let fresh_viewer = c.admit(a, Principal(2)).unwrap();
    assert_eq!(c.read(&viewer, a, Job(2)), Err(Failure::Stale));
    assert_eq!(c.read(&fresh_viewer, a, Job(1)), Ok(Status::OutcomeUnknown));
    assert_eq!(
        c.read(&fresh_viewer, a, Job(2)),
        Ok(Status::RuntimeExited(0))
    );
}

#[test]
fn runtime_generation_rotation_requires_new_grants_and_receipt_correlation() {
    let (mut c, a, _) = setup();
    let old_worker = c.admit(a, Principal(1)).unwrap();
    let old_viewer = c.admit(a, Principal(2)).unwrap();
    let old_receipt = c.reserve(&old_worker, a, Job(1)).unwrap();
    let a2 = c.rotate(a).unwrap();
    assert!(matches!(c.admit(a2, Principal(1)), Err(Failure::Denied)));
    assert_eq!(c.read(&old_viewer, a, Job(1)), Err(Failure::Stale));
    assert_eq!(
        c.observe_exit(&old_worker, &old_receipt, 0),
        Err(Failure::Stale)
    );
    c.grant(a2, Principal(1), None, Role::Worker, true).unwrap();
    c.grant(a2, Principal(2), None, Role::Viewer, true).unwrap();
    let worker = c.admit(a2, Principal(1)).unwrap();
    let viewer = c.admit(a2, Principal(2)).unwrap();
    assert_eq!(c.read(&viewer, a2, Job(1)), Ok(Status::NotReserved));
    let receipt = c.reserve(&worker, a2, Job(1)).unwrap();
    assert_eq!(
        c.observe_exit(&worker, &old_receipt, 0),
        Err(Failure::Denied)
    );
    assert_eq!(c.read(&viewer, a2, Job(1)), Ok(Status::OutcomeUnknown));
    c.observe_exit(&worker, &receipt, 4).unwrap();
    assert_eq!(c.read(&viewer, a2, Job(1)), Ok(Status::RuntimeExited(4)));
    assert_eq!(c.jobs[&old_receipt.key].status, Status::OutcomeUnknown);
}
