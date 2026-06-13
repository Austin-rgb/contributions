//! Library root for SQLite repository layer

pub mod community;
pub mod contribution;
mod handlers;
pub mod membership;
pub mod submission;
use std::sync::Arc;

use actix_web::web::ServiceConfig;
pub use handlers::configure_routes;
use sqlx::{Pool, Sqlite, SqlitePool};

use crate::{
    community::{CommunityRepository, SqliteCommunityRepository},
    contribution::{ContributionRepository, SqliteContributionRepository},
    membership::{MembershipRepository, SqliteMembershipRepository},
    submission::{SqliteSubmissionRepository, SubmissionRepository},
};

pub struct Module {
    communities: Arc<dyn CommunityRepository>,
    membership: Arc<dyn MembershipRepository>,
    contributions: Arc<dyn ContributionRepository>,
    submissions: Arc<dyn SubmissionRepository>,
}

impl Module {
    pub fn config(&self, cfg: &mut ServiceConfig) {
        cfg.app_data(self.communities.clone())
            .app_data(self.membership.clone())
            .app_data(self.contributions.clone())
            .app_data(self.submissions.clone())
            .configure(configure_routes);
    }

    pub fn new(pool: Pool<Sqlite>) -> Self {
        Self {
            communities: Arc::new(SqliteCommunityRepository::new(pool.clone())),
            membership: Arc::new(SqliteMembershipRepository::new(pool.clone())),
            contributions: Arc::new(SqliteContributionRepository::new(pool.clone())),
            submissions: Arc::new(SqliteSubmissionRepository::new(pool)),
        }
    }
}
