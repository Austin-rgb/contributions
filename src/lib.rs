//! Library root for SQLite repository layer

pub mod community;
pub mod contribution;
mod handlers;
pub mod membership;
pub mod submission;
use crate::{
    contribution::{ContributionRepository, SqliteContributionRepository},
    submission::{SqliteSubmissionRepository, SubmissionRepository},
};
use actix_web::web;
use actix_web::web::ServiceConfig;
use groups::Module as GroupsModule;
pub use handlers::configure_routes;
use sqlx::{Pool, Sqlite};
use std::sync::Arc;

pub struct Module {
    groups: GroupsModule,
    contributions: Arc<dyn ContributionRepository>,
    submissions: Arc<dyn SubmissionRepository>,
}

impl Module {
    pub fn config(&self, cfg: &mut ServiceConfig) {
        cfg.service(web::scope("/groups").configure(|cfg| self.groups.config(cfg)))
            .app_data(self.contributions.clone())
            .app_data(self.submissions.clone())
            .configure(configure_routes);
    }

    pub fn new(pool: Pool<Sqlite>) -> Self {
        Self {
            groups: GroupsModule::new(pool.clone()),
            contributions: Arc::new(SqliteContributionRepository::new(pool.clone())),
            submissions: Arc::new(SqliteSubmissionRepository::new(pool)),
        }
    }
}
