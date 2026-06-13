use chrono::{DateTime, Utc};
use sqlx::{FromRow, SqlitePool};
use uuid::Uuid;

#[derive(Debug, thiserror::Error)]
pub enum ContributionRepositoryError {
    #[error("contribution not found")]
    NotFound,

    #[error(transparent)]
    Sqlx(#[from] sqlx::Error),
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, FromRow)]
pub struct Contribution {
    pub id: Uuid,
    pub community: Uuid,
    pub title: String,
    pub created: DateTime<Utc>,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct CreateContribution {
    pub community: Uuid,
    pub title: String,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, Default)]
pub struct UpdateContribution {
    pub community: Option<Uuid>,
    pub title: Option<String>,
}

#[async_trait::async_trait]
pub trait ContributionRepository: Send + Sync {
    async fn create(
        &self,
        request: CreateContribution,
    ) -> Result<Contribution, ContributionRepositoryError>;

    async fn get_by_id(&self, id: Uuid) -> Result<Contribution, ContributionRepositoryError>;

    async fn list(&self) -> Result<Vec<Contribution>, ContributionRepositoryError>;

    async fn list_by_community(
        &self,
        community: Uuid,
    ) -> Result<Vec<Contribution>, ContributionRepositoryError>;

    /// Returns contributions scoped to communities `member` belongs to.
    async fn list_by_member(
        &self,
        member: Uuid,
    ) -> Result<Vec<Contribution>, ContributionRepositoryError>;

    async fn update(
        &self,
        id: Uuid,
        request: UpdateContribution,
    ) -> Result<Contribution, ContributionRepositoryError>;

    async fn delete(&self, id: Uuid) -> Result<(), ContributionRepositoryError>;
}

#[derive(Clone)]
pub struct SqliteContributionRepository {
    pool: SqlitePool,
}

impl SqliteContributionRepository {
    pub fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }
}

#[async_trait::async_trait]
impl ContributionRepository for SqliteContributionRepository {
    async fn create(
        &self,
        request: CreateContribution,
    ) -> Result<Contribution, ContributionRepositoryError> {
        let contribution = Contribution {
            id: Uuid::new_v4(),
            community: request.community,
            title: request.title,
            created: Utc::now(),
        };

        sqlx::query!(
            r#"
            INSERT INTO contributions (
                id,
                community,
                title,
                created
            )
            VALUES (?1, ?2, ?3, ?4)
            "#,
            contribution.id,
            contribution.community,
            contribution.title,
            contribution.created,
        )
        .execute(&self.pool)
        .await?;

        Ok(contribution)
    }

    async fn get_by_id(&self, id: Uuid) -> Result<Contribution, ContributionRepositoryError> {
        sqlx::query_as!(
            Contribution,
            r#"
            SELECT
                id as "id: Uuid",
                community as "community: Uuid",
                title,
                created as "created: DateTime<Utc>"
            FROM contributions
            WHERE id = ?1
            "#,
            id,
        )
        .fetch_optional(&self.pool)
        .await?
        .ok_or(ContributionRepositoryError::NotFound)
    }

    async fn list(&self) -> Result<Vec<Contribution>, ContributionRepositoryError> {
        Ok(sqlx::query_as!(
            Contribution,
            r#"
                SELECT
                    id as "id: Uuid",
                    community as "community: Uuid",
                    title,
                    created as "created: DateTime<Utc>"
                FROM contributions
                ORDER BY created DESC
                "#
        )
        .fetch_all(&self.pool)
        .await?)
    }

    async fn list_by_community(
        &self,
        community: Uuid,
    ) -> Result<Vec<Contribution>, ContributionRepositoryError> {
        Ok(sqlx::query_as!(
            Contribution,
            r#"
                SELECT
                    id as "id: Uuid",
                    community as "community: Uuid",
                    title,
                    created as "created: DateTime<Utc>"
                FROM contributions
                WHERE community = ?1
                ORDER BY created DESC
                "#,
            community,
        )
        .fetch_all(&self.pool)
        .await?)
    }

    async fn list_by_member(
        &self,
        member: Uuid,
    ) -> Result<Vec<Contribution>, ContributionRepositoryError> {
        Ok(sqlx::query_as!(
            Contribution,
            r#"
                SELECT
                    c.id as "id: Uuid",
                    c.community as "community: Uuid",
                    c.title,
                    c.created as "created: DateTime<Utc>"
                FROM contributions c
                INNER JOIN memberships m ON m.community = c.community
                WHERE m.member = ?1
                ORDER BY c.created DESC
                "#,
            member,
        )
        .fetch_all(&self.pool)
        .await?)
    }

    async fn update(
        &self,
        id: Uuid,
        request: UpdateContribution,
    ) -> Result<Contribution, ContributionRepositoryError> {
        let contribution = self.get_by_id(id).await?;

        let community = request.community.unwrap_or(contribution.community);
        let title = request.title.unwrap_or(contribution.title);

        let result = sqlx::query!(
            r#"
            UPDATE contributions
            SET
                community = ?1,
                title = ?2
            WHERE id = ?3
            "#,
            community,
            title,
            id,
        )
        .execute(&self.pool)
        .await?;

        if result.rows_affected() == 0 {
            return Err(ContributionRepositoryError::NotFound);
        }

        self.get_by_id(id).await
    }

    async fn delete(&self, id: Uuid) -> Result<(), ContributionRepositoryError> {
        let result = sqlx::query!(
            r#"
            DELETE FROM contributions
            WHERE id = ?1
            "#,
            id,
        )
        .execute(&self.pool)
        .await?;

        if result.rows_affected() == 0 {
            return Err(ContributionRepositoryError::NotFound);
        }

        Ok(())
    }
}
