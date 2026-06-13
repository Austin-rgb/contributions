//! Library root for SQLite repository layer

pub mod community;
pub mod membership;
pub mod contribution;
pub mod submission;

use sqlx::SqlitePool;

/// Shared database layer for all repositories.
///
/// This is the primary entry point for application code.
#[derive(Clone)]
pub struct Repositories {
    pub communities: community::SqliteCommunityRepository,
    pub memberships: membership::SqliteMembershipRepository,
    pub contributions: contribution::SqliteContributionRepository,
    pub submissions: submission::SqliteSubmissionRepository,
}

impl Repositories {
    /// Initialize all repositories from a shared SQLite pool.
    pub fn new(pool: SqlitePool) -> Self {
        Self {
            communities: community::SqliteCommunityRepository::new(pool.clone()),
            memberships: membership::SqliteMembershipRepository::new(pool.clone()),
            contributions: contribution::SqliteContributionRepository::new(pool.clone()),
            submissions: submission::SqliteSubmissionRepository::new(pool),
        }
    }

    /// Convenience accessor for raw pool (if needed for migrations, etc.)
    pub fn pool(&self) -> &SqlitePool {
        &self.submissions.pool
    }
}

/// Re-export commonly used domain types for convenience.
pub mod prelude {
    pub use crate::community::{
        Community, CreateCommunity, UpdateCommunity, CommunityRepository,
    };

    pub use crate::membership::{
        Membership, CreateMembership, UpdateMembership, MembershipRepository,
    };

    pub use crate::contribution::{
        Contribution, CreateContribution, UpdateContribution, ContributionRepository,
    };

    pub use crate::submission::{
        Submission, CreateSubmission, SubmissionRepository,
    };
}
