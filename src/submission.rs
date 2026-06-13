use chrono::{DateTime, Utc};
use sqlx::FromRow;
use uuid::Uuid;

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, FromRow)]
pub struct Submission {
    pub id: Uuid,
    pub amount: i64,
    pub member: Uuid,
    pub contribution: Uuid,
    pub created: DateTime<Utc>,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct CreateSubmission {
    pub amount: u64,
    pub member: Uuid,
    pub contribution: Uuid,
}

#[derive(Debug, thiserror::Error)]
pub enum SubmissionRepositoryError {
    #[error("submission not found")]
    NotFound,

    #[error("amount exceeds supported range")]
    InvalidAmount,

    #[error(transparent)]
    Sqlx(#[from] sqlx::Error),
}

#[async_trait::async_trait]
pub trait SubmissionRepository: Send + Sync {
    async fn create(
        &self,
        request: CreateSubmission,
    ) -> Result<Submission, SubmissionRepositoryError>;

    async fn get_by_id(&self, id: Uuid) -> Result<Submission, SubmissionRepositoryError>;

    async fn list(&self) -> Result<Vec<Submission>, SubmissionRepositoryError>;

    async fn list_by_contribution(
        &self,
        contribution: Uuid,
    ) -> Result<Vec<Submission>, SubmissionRepositoryError>;

    async fn list_by_member(
        &self,
        member: Uuid,
    ) -> Result<Vec<Submission>, SubmissionRepositoryError>;

    /// Returns submissions for a contribution, only if `member` belongs to its community.
    async fn list_by_contribution_scoped(
        &self,
        contribution: Uuid,
        member: Uuid,
    ) -> Result<Vec<Submission>, SubmissionRepositoryError>;

    /// Returns submissions scoped to communities `member` belongs to.
    async fn list_scoped_by_member(
        &self,
        member: Uuid,
    ) -> Result<Vec<Submission>, SubmissionRepositoryError>;

    async fn delete(&self, id: Uuid) -> Result<(), SubmissionRepositoryError>;
}

use sqlx::SqlitePool;

#[derive(Clone)]
pub struct SqliteSubmissionRepository {
    pub pool: SqlitePool,
}

impl SqliteSubmissionRepository {
    pub fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }
}

#[async_trait::async_trait]
impl SubmissionRepository for SqliteSubmissionRepository {
    async fn create(
        &self,
        request: CreateSubmission,
    ) -> Result<Submission, SubmissionRepositoryError> {
        let amount =
            i64::try_from(request.amount).map_err(|_| SubmissionRepositoryError::InvalidAmount)?;

        let submission = Submission {
            id: Uuid::new_v4(),
            amount,
            member: request.member,
            contribution: request.contribution,
            created: Utc::now(),
        };

        sqlx::query!(
            r#"
            INSERT INTO submissions (
                id,
                amount,
                member,
                contribution,
                created
            )
            VALUES (?1, ?2, ?3, ?4, ?5)
            "#,
            submission.id,
            submission.amount,
            submission.member,
            submission.contribution,
            submission.created,
        )
        .execute(&self.pool)
        .await?;

        Ok(submission)
    }

    async fn get_by_id(&self, id: Uuid) -> Result<Submission, SubmissionRepositoryError> {
        sqlx::query_as!(
            Submission,
            r#"
            SELECT
                id as "id: Uuid",
                amount,
                member as "member: Uuid",
                contribution as "contribution: Uuid",
                created as "created: DateTime<Utc>"
            FROM submissions
            WHERE id = ?1
            "#,
            id,
        )
        .fetch_optional(&self.pool)
        .await?
        .ok_or(SubmissionRepositoryError::NotFound)
    }

    async fn list(&self) -> Result<Vec<Submission>, SubmissionRepositoryError> {
        Ok(sqlx::query_as!(
            Submission,
            r#"
                SELECT
                    id as "id: Uuid",
                    amount,
                    member as "member: Uuid",
                    contribution as "contribution: Uuid",
                    created as "created: DateTime<Utc>"
                FROM submissions
                ORDER BY created DESC
                "#
        )
        .fetch_all(&self.pool)
        .await?)
    }

    async fn list_by_contribution(
        &self,
        contribution: Uuid,
    ) -> Result<Vec<Submission>, SubmissionRepositoryError> {
        Ok(sqlx::query_as!(
            Submission,
            r#"
                SELECT
                    id as "id: Uuid",
                    amount,
                    member as "member: Uuid",
                    contribution as "contribution: Uuid",
                    created as "created: DateTime<Utc>"
                FROM submissions
                WHERE contribution = ?1
                ORDER BY created DESC
                "#,
            contribution,
        )
        .fetch_all(&self.pool)
        .await?)
    }

    async fn list_by_member(
        &self,
        member: Uuid,
    ) -> Result<Vec<Submission>, SubmissionRepositoryError> {
        Ok(sqlx::query_as!(
            Submission,
            r#"
                SELECT
                    id as "id: Uuid",
                    amount,
                    member as "member: Uuid",
                    contribution as "contribution: Uuid",
                    created as "created: DateTime<Utc>"
                FROM submissions
                WHERE member = ?1
                ORDER BY created DESC
                "#,
            member,
        )
        .fetch_all(&self.pool)
        .await?)
    }

    async fn list_by_contribution_scoped(
        &self,
        contribution: Uuid,
        member: Uuid,
    ) -> Result<Vec<Submission>, SubmissionRepositoryError> {
        Ok(sqlx::query_as!(
            Submission,
            r#"
                SELECT
                    s.id as "id: Uuid",
                    s.amount,
                    s.member as "member: Uuid",
                    s.contribution as "contribution: Uuid",
                    s.created as "created: DateTime<Utc>"
                FROM submissions s
                INNER JOIN contributions c ON c.id = s.contribution
                INNER JOIN memberships m ON m.community = c.community
                WHERE s.contribution = ?1
                  AND m.member = ?2
                ORDER BY s.created DESC
                "#,
            contribution,
            member,
        )
        .fetch_all(&self.pool)
        .await?)
    }

    async fn list_scoped_by_member(
        &self,
        member: Uuid,
    ) -> Result<Vec<Submission>, SubmissionRepositoryError> {
        Ok(sqlx::query_as!(
            Submission,
            r#"
                SELECT
                    s.id as "id: Uuid",
                    s.amount,
                    s.member as "member: Uuid",
                    s.contribution as "contribution: Uuid",
                    s.created as "created: DateTime<Utc>"
                FROM submissions s
                INNER JOIN contributions c ON c.id = s.contribution
                INNER JOIN memberships m ON m.community = c.community
                WHERE m.member = ?1
                ORDER BY s.created DESC
                "#,
            member,
        )
        .fetch_all(&self.pool)
        .await?)
    }

    async fn delete(&self, id: Uuid) -> Result<(), SubmissionRepositoryError> {
        let result = sqlx::query!(
            r#"
            DELETE FROM submissions
            WHERE id = ?1
            "#,
            id,
        )
        .execute(&self.pool)
        .await?;

        if result.rows_affected() == 0 {
            return Err(SubmissionRepositoryError::NotFound);
        }

        Ok(())
    }
}
