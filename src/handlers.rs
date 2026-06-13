// handlers.rs
use actix_web::{HttpResponse, Responder, delete, get, post, put, web};
use actixutils::{Auth, Identity};
use std::sync::Arc;
use uuid::Uuid;

use crate::community::{
    CommunityRepository, CommunityRepositoryError, CreateCommunity, SqliteCommunityRepository,
    UpdateCommunity,
};
use crate::contribution::{
    ContributionRepository, ContributionRepositoryError, CreateContribution,
    SqliteContributionRepository, UpdateContribution,
};
use crate::membership::{
    CreateMembership, MembershipRepository, MembershipRepositoryError, SqliteMembershipRepository,
    UpdateMembership,
};
use crate::submission::{
    CreateSubmission, SqliteSubmissionRepository, SubmissionRepository, SubmissionRepositoryError,
};

// Helper for error responses
fn error_response(
    error: impl std::fmt::Display,
    status: actix_web::http::StatusCode,
) -> HttpResponse {
    HttpResponse::build(status).json(serde_json::json!({
        "error": error.to_string()
    }))
}

/// Returns Ok(()) if `user_id` has a membership in `community_id`, or an
/// HttpResponse::Forbidden if not.  Internal errors surface as 500.
async fn assert_member_of(
    membership_repo: &SqliteMembershipRepository,
    user_id: Uuid,
    community_id: Uuid,
) -> Result<(), HttpResponse> {
    match membership_repo.list_by_member(user_id).await {
        Err(e) => Err(error_response(e, actix_web::http::StatusCode::INTERNAL_SERVER_ERROR)),
        Ok(memberships) => {
            if memberships.iter().any(|m| m.community == community_id) {
                Ok(())
            } else {
                Err(error_response(
                    "Forbidden",
                    actix_web::http::StatusCode::FORBIDDEN,
                ))
            }
        }
    }
}

// ============ Community Handlers ============

#[post("/communities")]
async fn create_community(
    Auth(_user): Auth<Identity>,
    repo: web::Data<Arc<SqliteCommunityRepository>>,
    request: web::Json<CreateCommunity>,
) -> impl Responder {
    match repo.create(request.into_inner()).await {
        Ok(community) => HttpResponse::Created().json(community),
        Err(e) => error_response(e, actix_web::http::StatusCode::INTERNAL_SERVER_ERROR),
    }
}

#[get("/communities/{id}")]
async fn get_community(
    Auth(user): Auth<Identity>,
    repo: web::Data<Arc<SqliteCommunityRepository>>,
    membership_repo: web::Data<Arc<SqliteMembershipRepository>>,
    path: web::Path<Uuid>,
) -> impl Responder {
    let id = path.into_inner();
    if let Err(resp) = assert_member_of(&membership_repo, user.sub, id).await {
        return resp;
    }
    match repo.get_by_id(id).await {
        Ok(community) => HttpResponse::Ok().json(community),
        Err(CommunityRepositoryError::NotFound) => {
            error_response("Community not found", actix_web::http::StatusCode::NOT_FOUND)
        }
        Err(e) => error_response(e, actix_web::http::StatusCode::INTERNAL_SERVER_ERROR),
    }
}

/// Lists only the communities the authenticated user is a member of.
#[get("/communities")]
async fn list_communities(
    Auth(user): Auth<Identity>,
    repo: web::Data<Arc<SqliteCommunityRepository>>,
    membership_repo: web::Data<Arc<SqliteMembershipRepository>>,
) -> impl Responder {
    // Fetch the user's memberships to get the set of allowed community IDs.
    let memberships = match membership_repo.list_by_member(user.sub).await {
        Ok(m) => m,
        Err(e) => return error_response(e, actix_web::http::StatusCode::INTERNAL_SERVER_ERROR),
    };
    let allowed: std::collections::HashSet<Uuid> =
        memberships.into_iter().map(|m| m.community).collect();

    match repo.list().await {
        Ok(communities) => {
            let visible: Vec<_> = communities
                .into_iter()
                .filter(|c| allowed.contains(&c.id))
                .collect();
            HttpResponse::Ok().json(visible)
        }
        Err(e) => error_response(e, actix_web::http::StatusCode::INTERNAL_SERVER_ERROR),
    }
}

#[put("/communities/{id}")]
async fn update_community(
    Auth(user): Auth<Identity>,
    repo: web::Data<Arc<SqliteCommunityRepository>>,
    membership_repo: web::Data<Arc<SqliteMembershipRepository>>,
    path: web::Path<Uuid>,
    request: web::Json<UpdateCommunity>,
) -> impl Responder {
    let id = path.into_inner();
    if let Err(resp) = assert_member_of(&membership_repo, user.sub, id).await {
        return resp;
    }
    match repo.update(id, request.into_inner()).await {
        Ok(community) => HttpResponse::Ok().json(community),
        Err(CommunityRepositoryError::NotFound) => {
            error_response("Community not found", actix_web::http::StatusCode::NOT_FOUND)
        }
        Err(e) => error_response(e, actix_web::http::StatusCode::INTERNAL_SERVER_ERROR),
    }
}

#[delete("/communities/{id}")]
async fn delete_community(
    Auth(user): Auth<Identity>,
    repo: web::Data<Arc<SqliteCommunityRepository>>,
    membership_repo: web::Data<Arc<SqliteMembershipRepository>>,
    path: web::Path<Uuid>,
) -> impl Responder {
    let id = path.into_inner();
    if let Err(resp) = assert_member_of(&membership_repo, user.sub, id).await {
        return resp;
    }
    match repo.delete(id).await {
        Ok(()) => HttpResponse::NoContent().finish(),
        Err(CommunityRepositoryError::NotFound) => {
            error_response("Community not found", actix_web::http::StatusCode::NOT_FOUND)
        }
        Err(e) => error_response(e, actix_web::http::StatusCode::INTERNAL_SERVER_ERROR),
    }
}

// ============ Contribution Handlers ============

/// Creating a contribution requires membership in the target community.
#[post("/contributions")]
async fn create_contribution(
    Auth(user): Auth<Identity>,
    repo: web::Data<Arc<SqliteContributionRepository>>,
    membership_repo: web::Data<Arc<SqliteMembershipRepository>>,
    request: web::Json<CreateContribution>,
) -> impl Responder {
    let request_inner = request.into_inner();
    if let Err(resp) = assert_member_of(&membership_repo, user.sub, request_inner.community).await {
        return resp;
    }
    match repo.create(request_inner).await {
        Ok(contribution) => HttpResponse::Created().json(contribution),
        Err(e) => error_response(e, actix_web::http::StatusCode::INTERNAL_SERVER_ERROR),
    }
}

#[get("/contributions/{id}")]
async fn get_contribution(
    Auth(user): Auth<Identity>,
    repo: web::Data<Arc<SqliteContributionRepository>>,
    membership_repo: web::Data<Arc<SqliteMembershipRepository>>,
    path: web::Path<Uuid>,
) -> impl Responder {
    let id = path.into_inner();
    // Fetch the contribution first to learn which community it belongs to.
    let contribution = match repo.get_by_id(id).await {
        Ok(c) => c,
        Err(ContributionRepositoryError::NotFound) => {
            return error_response(
                "Contribution not found",
                actix_web::http::StatusCode::NOT_FOUND,
            )
        }
        Err(e) => return error_response(e, actix_web::http::StatusCode::INTERNAL_SERVER_ERROR),
    };
    if let Err(resp) = assert_member_of(&membership_repo, user.sub, contribution.community).await {
        return resp;
    }
    HttpResponse::Ok().json(contribution)
}

/// Lists only contributions belonging to communities the user is a member of.
#[get("/contributions")]
async fn list_contributions(
    Auth(user): Auth<Identity>,
    repo: web::Data<Arc<SqliteContributionRepository>>,
    membership_repo: web::Data<Arc<SqliteMembershipRepository>>,
) -> impl Responder {
    let memberships = match membership_repo.list_by_member(user.sub).await {
        Ok(m) => m,
        Err(e) => return error_response(e, actix_web::http::StatusCode::INTERNAL_SERVER_ERROR),
    };
    let allowed: std::collections::HashSet<Uuid> =
        memberships.into_iter().map(|m| m.community).collect();

    match repo.list().await {
        Ok(contributions) => {
            let visible: Vec<_> = contributions
                .into_iter()
                .filter(|c| allowed.contains(&c.community))
                .collect();
            HttpResponse::Ok().json(visible)
        }
        Err(e) => error_response(e, actix_web::http::StatusCode::INTERNAL_SERVER_ERROR),
    }
}

#[get("/communities/{community_id}/contributions")]
async fn list_contributions_by_community(
    Auth(user): Auth<Identity>,
    repo: web::Data<Arc<SqliteContributionRepository>>,
    membership_repo: web::Data<Arc<SqliteMembershipRepository>>,
    path: web::Path<Uuid>,
) -> impl Responder {
    let community_id = path.into_inner();
    if let Err(resp) = assert_member_of(&membership_repo, user.sub, community_id).await {
        return resp;
    }
    match repo.list_by_community(community_id).await {
        Ok(contributions) => HttpResponse::Ok().json(contributions),
        Err(e) => error_response(e, actix_web::http::StatusCode::INTERNAL_SERVER_ERROR),
    }
}

#[put("/contributions/{id}")]
async fn update_contribution(
    Auth(user): Auth<Identity>,
    repo: web::Data<Arc<SqliteContributionRepository>>,
    membership_repo: web::Data<Arc<SqliteMembershipRepository>>,
    path: web::Path<Uuid>,
    request: web::Json<UpdateContribution>,
) -> impl Responder {
    let id = path.into_inner();
    let contribution = match repo.get_by_id(id).await {
        Ok(c) => c,
        Err(ContributionRepositoryError::NotFound) => {
            return error_response(
                "Contribution not found",
                actix_web::http::StatusCode::NOT_FOUND,
            )
        }
        Err(e) => return error_response(e, actix_web::http::StatusCode::INTERNAL_SERVER_ERROR),
    };
    if let Err(resp) = assert_member_of(&membership_repo, user.sub, contribution.community).await {
        return resp;
    }
    match repo.update(id, request.into_inner()).await {
        Ok(contribution) => HttpResponse::Ok().json(contribution),
        Err(ContributionRepositoryError::NotFound) => {
            error_response("Contribution not found", actix_web::http::StatusCode::NOT_FOUND)
        }
        Err(e) => error_response(e, actix_web::http::StatusCode::INTERNAL_SERVER_ERROR),
    }
}

#[delete("/contributions/{id}")]
async fn delete_contribution(
    Auth(user): Auth<Identity>,
    repo: web::Data<Arc<SqliteContributionRepository>>,
    membership_repo: web::Data<Arc<SqliteMembershipRepository>>,
    path: web::Path<Uuid>,
) -> impl Responder {
    let id = path.into_inner();
    let contribution = match repo.get_by_id(id).await {
        Ok(c) => c,
        Err(ContributionRepositoryError::NotFound) => {
            return error_response(
                "Contribution not found",
                actix_web::http::StatusCode::NOT_FOUND,
            )
        }
        Err(e) => return error_response(e, actix_web::http::StatusCode::INTERNAL_SERVER_ERROR),
    };
    if let Err(resp) = assert_member_of(&membership_repo, user.sub, contribution.community).await {
        return resp;
    }
    match repo.delete(id).await {
        Ok(()) => HttpResponse::NoContent().finish(),
        Err(ContributionRepositoryError::NotFound) => {
            error_response("Contribution not found", actix_web::http::StatusCode::NOT_FOUND)
        }
        Err(e) => error_response(e, actix_web::http::StatusCode::INTERNAL_SERVER_ERROR),
    }
}

// ============ Membership Handlers ============

#[post("/memberships")]
async fn create_membership(
    Auth(_user): Auth<Identity>,
    repo: web::Data<Arc<SqliteMembershipRepository>>,
    request: web::Json<CreateMembership>,
) -> impl Responder {
    match repo.create(request.into_inner()).await {
        Ok(membership) => HttpResponse::Created().json(membership),
        Err(e) => error_response(e, actix_web::http::StatusCode::INTERNAL_SERVER_ERROR),
    }
}

/// Only allows fetching a membership record that belongs to the authenticated user.
#[get("/memberships/{id}")]
async fn get_membership(
    Auth(user): Auth<Identity>,
    repo: web::Data<Arc<SqliteMembershipRepository>>,
    path: web::Path<Uuid>,
) -> impl Responder {
    let id = path.into_inner();
    match repo.get_by_id(id).await {
        Ok(membership) if membership.member == user.sub => HttpResponse::Ok().json(membership),
        Ok(_) => error_response("Forbidden", actix_web::http::StatusCode::FORBIDDEN),
        Err(MembershipRepositoryError::NotFound) => {
            error_response("Membership not found", actix_web::http::StatusCode::NOT_FOUND)
        }
        Err(e) => error_response(e, actix_web::http::StatusCode::INTERNAL_SERVER_ERROR),
    }
}

/// Lists only the authenticated user's own memberships.
#[get("/memberships")]
async fn list_memberships(
    Auth(user): Auth<Identity>,
    repo: web::Data<Arc<SqliteMembershipRepository>>,
) -> impl Responder {
    match repo.list_by_member(user.sub).await {
        Ok(memberships) => HttpResponse::Ok().json(memberships),
        Err(e) => error_response(e, actix_web::http::StatusCode::INTERNAL_SERVER_ERROR),
    }
}

#[put("/memberships/{id}")]
async fn update_membership(
    Auth(user): Auth<Identity>,
    repo: web::Data<Arc<SqliteMembershipRepository>>,
    path: web::Path<Uuid>,
    request: web::Json<UpdateMembership>,
) -> impl Responder {
    let id = path.into_inner();
    // Only the owner of the membership record may update it.
    match repo.get_by_id(id).await {
        Ok(membership) if membership.member != user.sub => {
            return error_response("Forbidden", actix_web::http::StatusCode::FORBIDDEN)
        }
        Ok(_) => {}
        Err(MembershipRepositoryError::NotFound) => {
            return error_response(
                "Membership not found",
                actix_web::http::StatusCode::NOT_FOUND,
            )
        }
        Err(e) => return error_response(e, actix_web::http::StatusCode::INTERNAL_SERVER_ERROR),
    }
    match repo.update(id, request.into_inner()).await {
        Ok(membership) => HttpResponse::Ok().json(membership),
        Err(MembershipRepositoryError::NotFound) => {
            error_response("Membership not found", actix_web::http::StatusCode::NOT_FOUND)
        }
        Err(e) => error_response(e, actix_web::http::StatusCode::INTERNAL_SERVER_ERROR),
    }
}

#[delete("/memberships/{id}")]
async fn delete_membership(
    Auth(user): Auth<Identity>,
    repo: web::Data<Arc<SqliteMembershipRepository>>,
    path: web::Path<Uuid>,
) -> impl Responder {
    let id = path.into_inner();
    match repo.get_by_id(id).await {
        Ok(membership) if membership.member != user.sub => {
            return error_response("Forbidden", actix_web::http::StatusCode::FORBIDDEN)
        }
        Ok(_) => {}
        Err(MembershipRepositoryError::NotFound) => {
            return error_response(
                "Membership not found",
                actix_web::http::StatusCode::NOT_FOUND,
            )
        }
        Err(e) => return error_response(e, actix_web::http::StatusCode::INTERNAL_SERVER_ERROR),
    }
    match repo.delete(id).await {
        Ok(()) => HttpResponse::NoContent().finish(),
        Err(MembershipRepositoryError::NotFound) => {
            error_response("Membership not found", actix_web::http::StatusCode::NOT_FOUND)
        }
        Err(e) => error_response(e, actix_web::http::StatusCode::INTERNAL_SERVER_ERROR),
    }
}

// ============ Submission Handlers ============

#[post("/submissions")]
async fn create_submission(
    Auth(user): Auth<Identity>,
    repo: web::Data<Arc<SqliteSubmissionRepository>>,
    contribution_repo: web::Data<Arc<SqliteContributionRepository>>,
    membership_repo: web::Data<Arc<SqliteMembershipRepository>>,
    request: web::Json<CreateSubmission>,
) -> impl Responder {
    let mut request_inner = request.into_inner();
    // Force the submission to be owned by the authenticated user.
    request_inner.member = user.sub;

    // Verify the target contribution belongs to a community the user is in.
    let contribution = match contribution_repo.get_by_id(request_inner.contribution).await {
        Ok(c) => c,
        Err(ContributionRepositoryError::NotFound) => {
            return error_response(
                "Contribution not found",
                actix_web::http::StatusCode::NOT_FOUND,
            )
        }
        Err(e) => return error_response(e, actix_web::http::StatusCode::INTERNAL_SERVER_ERROR),
    };
    if let Err(resp) = assert_member_of(&membership_repo, user.sub, contribution.community).await {
        return resp;
    }

    match repo.create(request_inner).await {
        Ok(submission) => HttpResponse::Created().json(submission),
        Err(SubmissionRepositoryError::InvalidAmount) => {
            error_response("Invalid amount", actix_web::http::StatusCode::BAD_REQUEST)
        }
        Err(e) => error_response(e, actix_web::http::StatusCode::INTERNAL_SERVER_ERROR),
    }
}

#[get("/submissions/{id}")]
async fn get_submission(
    Auth(user): Auth<Identity>,
    repo: web::Data<Arc<SqliteSubmissionRepository>>,
    contribution_repo: web::Data<Arc<SqliteContributionRepository>>,
    membership_repo: web::Data<Arc<SqliteMembershipRepository>>,
    path: web::Path<Uuid>,
) -> impl Responder {
    let id = path.into_inner();
    let submission = match repo.get_by_id(id).await {
        Ok(s) => s,
        Err(SubmissionRepositoryError::NotFound) => {
            return error_response(
                "Submission not found",
                actix_web::http::StatusCode::NOT_FOUND,
            )
        }
        Err(e) => return error_response(e, actix_web::http::StatusCode::INTERNAL_SERVER_ERROR),
    };
    // Resolve the contribution to check community membership.
    let contribution = match contribution_repo.get_by_id(submission.contribution).await {
        Ok(c) => c,
        Err(e) => return error_response(e, actix_web::http::StatusCode::INTERNAL_SERVER_ERROR),
    };
    if let Err(resp) = assert_member_of(&membership_repo, user.sub, contribution.community).await {
        return resp;
    }
    HttpResponse::Ok().json(submission)
}

/// Lists only submissions belonging to contributions in communities the user is a member of.
#[get("/submissions")]
async fn list_submissions(
    Auth(user): Auth<Identity>,
    repo: web::Data<Arc<SqliteSubmissionRepository>>,
    contribution_repo: web::Data<Arc<SqliteContributionRepository>>,
    membership_repo: web::Data<Arc<SqliteMembershipRepository>>,
) -> impl Responder {
    let memberships = match membership_repo.list_by_member(user.sub).await {
        Ok(m) => m,
        Err(e) => return error_response(e, actix_web::http::StatusCode::INTERNAL_SERVER_ERROR),
    };
    let allowed_communities: std::collections::HashSet<Uuid> =
        memberships.into_iter().map(|m| m.community).collect();

    let all_contributions = match contribution_repo.list().await {
        Ok(c) => c,
        Err(e) => return error_response(e, actix_web::http::StatusCode::INTERNAL_SERVER_ERROR),
    };
    let allowed_contributions: std::collections::HashSet<Uuid> = all_contributions
        .into_iter()
        .filter(|c| allowed_communities.contains(&c.community))
        .map(|c| c.id)
        .collect();

    match repo.list().await {
        Ok(submissions) => {
            let visible: Vec<_> = submissions
                .into_iter()
                .filter(|s| allowed_contributions.contains(&s.contribution))
                .collect();
            HttpResponse::Ok().json(visible)
        }
        Err(e) => error_response(e, actix_web::http::StatusCode::INTERNAL_SERVER_ERROR),
    }
}

#[get("/contributions/{contribution_id}/submissions")]
async fn list_submissions_by_contribution(
    Auth(user): Auth<Identity>,
    repo: web::Data<Arc<SqliteSubmissionRepository>>,
    contribution_repo: web::Data<Arc<SqliteContributionRepository>>,
    membership_repo: web::Data<Arc<SqliteMembershipRepository>>,
    path: web::Path<Uuid>,
) -> impl Responder {
    let contribution_id = path.into_inner();
    let contribution = match contribution_repo.get_by_id(contribution_id).await {
        Ok(c) => c,
        Err(ContributionRepositoryError::NotFound) => {
            return error_response(
                "Contribution not found",
                actix_web::http::StatusCode::NOT_FOUND,
            )
        }
        Err(e) => return error_response(e, actix_web::http::StatusCode::INTERNAL_SERVER_ERROR),
    };
    if let Err(resp) = assert_member_of(&membership_repo, user.sub, contribution.community).await {
        return resp;
    }
    match repo.list_by_contribution(contribution_id).await {
        Ok(submissions) => HttpResponse::Ok().json(submissions),
        Err(e) => error_response(e, actix_web::http::StatusCode::INTERNAL_SERVER_ERROR),
    }
}

/// Restricted to the authenticated user's own submissions only.
#[get("/members/{member_id}/submissions")]
async fn list_submissions_by_member(
    Auth(user): Auth<Identity>,
    repo: web::Data<Arc<SqliteSubmissionRepository>>,
    path: web::Path<Uuid>,
) -> impl Responder {
    let member_id = path.into_inner();
    if member_id != user.sub {
        return error_response("Forbidden", actix_web::http::StatusCode::FORBIDDEN);
    }
    match repo.list_by_member(member_id).await {
        Ok(submissions) => HttpResponse::Ok().json(submissions),
        Err(e) => error_response(e, actix_web::http::StatusCode::INTERNAL_SERVER_ERROR),
    }
}

#[delete("/submissions/{id}")]
async fn delete_submission(
    Auth(user): Auth<Identity>,
    repo: web::Data<Arc<SqliteSubmissionRepository>>,
    contribution_repo: web::Data<Arc<SqliteContributionRepository>>,
    membership_repo: web::Data<Arc<SqliteMembershipRepository>>,
    path: web::Path<Uuid>,
) -> impl Responder {
    let id = path.into_inner();
    let submission = match repo.get_by_id(id).await {
        Ok(s) => s,
        Err(SubmissionRepositoryError::NotFound) => {
            return error_response(
                "Submission not found",
                actix_web::http::StatusCode::NOT_FOUND,
            )
        }
        Err(e) => return error_response(e, actix_web::http::StatusCode::INTERNAL_SERVER_ERROR),
    };
    let contribution = match contribution_repo.get_by_id(submission.contribution).await {
        Ok(c) => c,
        Err(e) => return error_response(e, actix_web::http::StatusCode::INTERNAL_SERVER_ERROR),
    };
    if let Err(resp) = assert_member_of(&membership_repo, user.sub, contribution.community).await {
        return resp;
    }
    match repo.delete(id).await {
        Ok(()) => HttpResponse::NoContent().finish(),
        Err(SubmissionRepositoryError::NotFound) => {
            error_response("Submission not found", actix_web::http::StatusCode::NOT_FOUND)
        }
        Err(e) => error_response(e, actix_web::http::StatusCode::INTERNAL_SERVER_ERROR),
    }
}

// ============ Route Configuration ============

pub fn configure_routes(cfg: &mut web::ServiceConfig) {
    cfg.service(create_community)
        .service(get_community)
        .service(list_communities)
        .service(update_community)
        .service(delete_community)
        .service(create_contribution)
        .service(get_contribution)
        .service(list_contributions)
        .service(list_contributions_by_community)
        .service(update_contribution)
        .service(delete_contribution)
        .service(create_membership)
        .service(get_membership)
        .service(list_memberships)
        .service(update_membership)
        .service(delete_membership)
        .service(create_submission)
        .service(get_submission)
        .service(list_submissions)
        .service(list_submissions_by_contribution)
        .service(list_submissions_by_member)
        .service(delete_submission);
}
