// handlers.rs
use crate::contribution::{
    ContributionRepository, ContributionRepositoryError, CreateContribution, UpdateContribution,
};
use crate::submission::{CreateSubmission, SubmissionRepository, SubmissionRepositoryError};
use actix_web::{HttpResponse, Responder, delete, get, post, put, web};
use actixutils::{Auth, Identity};
use groups::membership::MembershipRepository;
use std::sync::Arc;
use uuid::Uuid;

// Helper for error responses
fn error_response(
    error: impl std::fmt::Display,
    status: actix_web::http::StatusCode,
) -> HttpResponse {
    HttpResponse::build(status).json(serde_json::json!({
        "error": error.to_string()
    }))
}

// ============ Contribution Handlers ============

#[post("/contributions")]
async fn create_contribution(
    Auth(user): Auth<Identity>,
    repo: web::Data<Arc<dyn ContributionRepository>>,
    membership_repo: web::Data<Arc<dyn MembershipRepository>>,
    request: web::Json<CreateContribution>,
) -> impl Responder {
    let request_inner = request.into_inner();
    if !match membership_repo
        .exists(user.sub, request_inner.community)
        .await
    {
        Ok(f) => f,
        Err(_e) => return HttpResponse::InternalServerError().finish(),
    } {
        return HttpResponse::Forbidden().finish();
    }
    match repo.create(request_inner).await {
        Ok(contribution) => HttpResponse::Created().json(contribution),
        Err(e) => error_response(e, actix_web::http::StatusCode::INTERNAL_SERVER_ERROR),
    }
}

#[get("/contributions/{id}")]
async fn get_contribution(
    Auth(user): Auth<Identity>,
    repo: web::Data<Arc<dyn ContributionRepository>>,
    membership_repo: web::Data<Arc<dyn MembershipRepository>>,
    path: web::Path<Uuid>,
) -> impl Responder {
    let id = path.into_inner();
    let contribution = match repo.get_by_id(id).await {
        Ok(c) => c,
        Err(ContributionRepositoryError::NotFound) => {
            return error_response(
                "Contribution not found",
                actix_web::http::StatusCode::NOT_FOUND,
            );
        }
        Err(e) => return error_response(e, actix_web::http::StatusCode::INTERNAL_SERVER_ERROR),
    };
    if !match membership_repo.exists(user.sub, id).await {
        Ok(f) => f,
        Err(_e) => return HttpResponse::InternalServerError().finish(),
    } {
        return HttpResponse::Forbidden().finish();
    }
    HttpResponse::Ok().json(contribution)
}

/// Single JOIN query — no fan-out.
#[get("/contributions")]
async fn list_contributions(
    Auth(user): Auth<Identity>,
    repo: web::Data<Arc<dyn ContributionRepository>>,
) -> impl Responder {
    match repo.list_by_member(user.sub).await {
        Ok(contributions) => HttpResponse::Ok().json(contributions),
        Err(e) => error_response(e, actix_web::http::StatusCode::INTERNAL_SERVER_ERROR),
    }
}

#[get("/communities/{community_id}/contributions")]
async fn list_contributions_by_community(
    Auth(user): Auth<Identity>,
    repo: web::Data<Arc<dyn ContributionRepository>>,
    membership_repo: web::Data<Arc<dyn MembershipRepository>>,
    path: web::Path<Uuid>,
) -> impl Responder {
    let community_id = path.into_inner();
    if !match membership_repo.exists(user.sub, community_id).await {
        Ok(f) => f,
        Err(_e) => return HttpResponse::InternalServerError().finish(),
    } {
        return HttpResponse::Forbidden().finish();
    }
    match repo.list_by_community(community_id).await {
        Ok(contributions) => HttpResponse::Ok().json(contributions),
        Err(e) => error_response(e, actix_web::http::StatusCode::INTERNAL_SERVER_ERROR),
    }
}

#[put("/contributions/{id}")]
async fn update_contribution(
    Auth(user): Auth<Identity>,
    repo: web::Data<Arc<dyn ContributionRepository>>,
    membership_repo: web::Data<Arc<dyn MembershipRepository>>,
    path: web::Path<Uuid>,
    request: web::Json<UpdateContribution>,
) -> impl Responder {
    let id = path.into_inner();
    let _contribution = match repo.get_by_id(id).await {
        Ok(c) => c,
        Err(ContributionRepositoryError::NotFound) => {
            return error_response(
                "Contribution not found",
                actix_web::http::StatusCode::NOT_FOUND,
            );
        }
        Err(e) => return error_response(e, actix_web::http::StatusCode::INTERNAL_SERVER_ERROR),
    };
    if !match membership_repo.exists(user.sub, id).await {
        Ok(f) => f,
        Err(_e) => return HttpResponse::InternalServerError().finish(),
    } {
        return HttpResponse::Forbidden().finish();
    }
    match repo.update(id, request.into_inner()).await {
        Ok(contribution) => HttpResponse::Ok().json(contribution),
        Err(ContributionRepositoryError::NotFound) => error_response(
            "Contribution not found",
            actix_web::http::StatusCode::NOT_FOUND,
        ),
        Err(e) => error_response(e, actix_web::http::StatusCode::INTERNAL_SERVER_ERROR),
    }
}

#[delete("/contributions/{id}")]
async fn delete_contribution(
    Auth(user): Auth<Identity>,
    repo: web::Data<Arc<dyn ContributionRepository>>,
    membership_repo: web::Data<Arc<dyn MembershipRepository>>,
    path: web::Path<Uuid>,
) -> impl Responder {
    let id = path.into_inner();
    let _contribution = match repo.get_by_id(id).await {
        Ok(c) => c,
        Err(ContributionRepositoryError::NotFound) => {
            return error_response(
                "Contribution not found",
                actix_web::http::StatusCode::NOT_FOUND,
            );
        }
        Err(e) => return error_response(e, actix_web::http::StatusCode::INTERNAL_SERVER_ERROR),
    };
    if !match membership_repo.exists(user.sub, id).await {
        Ok(f) => f,
        Err(_e) => return HttpResponse::InternalServerError().finish(),
    } {
        return HttpResponse::Forbidden().finish();
    }
    match repo.delete(id).await {
        Ok(()) => HttpResponse::NoContent().finish(),
        Err(ContributionRepositoryError::NotFound) => error_response(
            "Contribution not found",
            actix_web::http::StatusCode::NOT_FOUND,
        ),
        Err(e) => error_response(e, actix_web::http::StatusCode::INTERNAL_SERVER_ERROR),
    }
}

// ============ Submission Handlers ============

#[post("/submissions")]
async fn create_submission(
    Auth(user): Auth<Identity>,
    repo: web::Data<Arc<dyn SubmissionRepository>>,
    contribution_repo: web::Data<Arc<dyn ContributionRepository>>,
    membership_repo: web::Data<Arc<dyn MembershipRepository>>,
    request: web::Json<CreateSubmission>,
) -> impl Responder {
    let mut request_inner = request.into_inner();
    request_inner.member = user.sub;

    let contribution = match contribution_repo
        .get_by_id(request_inner.contribution)
        .await
    {
        Ok(c) => c,
        Err(ContributionRepositoryError::NotFound) => {
            return error_response(
                "Contribution not found",
                actix_web::http::StatusCode::NOT_FOUND,
            );
        }
        Err(e) => return error_response(e, actix_web::http::StatusCode::INTERNAL_SERVER_ERROR),
    };
    if !match membership_repo
        .exists(user.sub, contribution.community)
        .await
    {
        Ok(f) => f,
        Err(_e) => return HttpResponse::InternalServerError().finish(),
    } {
        return HttpResponse::Forbidden().finish();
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
    repo: web::Data<Arc<dyn SubmissionRepository>>,
    contribution_repo: web::Data<Arc<dyn ContributionRepository>>,
    membership_repo: web::Data<Arc<dyn MembershipRepository>>,
    path: web::Path<Uuid>,
) -> impl Responder {
    let id = path.into_inner();
    let submission = match repo.get_by_id(id).await {
        Ok(s) => s,
        Err(SubmissionRepositoryError::NotFound) => {
            return error_response(
                "Submission not found",
                actix_web::http::StatusCode::NOT_FOUND,
            );
        }
        Err(e) => return error_response(e, actix_web::http::StatusCode::INTERNAL_SERVER_ERROR),
    };
    let _contribution = match contribution_repo.get_by_id(submission.contribution).await {
        Ok(c) => c,
        Err(e) => return error_response(e, actix_web::http::StatusCode::INTERNAL_SERVER_ERROR),
    };
    if !match membership_repo.exists(user.sub, id).await {
        Ok(f) => f,
        Err(_e) => return HttpResponse::InternalServerError().finish(),
    } {
        return HttpResponse::Forbidden().finish();
    }
    HttpResponse::Ok().json(submission)
}

/// Single JOIN query — no fan-out.
#[get("/submissions")]
async fn list_submissions(
    Auth(user): Auth<Identity>,
    repo: web::Data<Arc<dyn SubmissionRepository>>,
) -> impl Responder {
    match repo.list_scoped_by_member(user.sub).await {
        Ok(submissions) => HttpResponse::Ok().json(submissions),
        Err(e) => error_response(e, actix_web::http::StatusCode::INTERNAL_SERVER_ERROR),
    }
}

/// Single JOIN query — no fan-out.
#[get("/contributions/{contribution_id}/submissions")]
async fn list_submissions_by_contribution(
    Auth(user): Auth<Identity>,
    repo: web::Data<Arc<dyn SubmissionRepository>>,
    path: web::Path<Uuid>,
) -> impl Responder {
    let contribution_id = path.into_inner();
    match repo
        .list_by_contribution_scoped(contribution_id, user.sub)
        .await
    {
        Ok(submissions) => HttpResponse::Ok().json(submissions),
        Err(e) => error_response(e, actix_web::http::StatusCode::INTERNAL_SERVER_ERROR),
    }
}

/// Restricted to the authenticated user's own submissions only.
#[get("/members/{member_id}/submissions")]
async fn list_submissions_by_member(
    Auth(user): Auth<Identity>,
    repo: web::Data<Arc<dyn SubmissionRepository>>,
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
    repo: web::Data<Arc<dyn SubmissionRepository>>,
    contribution_repo: web::Data<Arc<dyn ContributionRepository>>,
    membership_repo: web::Data<Arc<dyn MembershipRepository>>,
    path: web::Path<Uuid>,
) -> impl Responder {
    let id = path.into_inner();
    let submission = match repo.get_by_id(id).await {
        Ok(s) => s,
        Err(SubmissionRepositoryError::NotFound) => {
            return error_response(
                "Submission not found",
                actix_web::http::StatusCode::NOT_FOUND,
            );
        }
        Err(e) => return error_response(e, actix_web::http::StatusCode::INTERNAL_SERVER_ERROR),
    };
    let _contribution = match contribution_repo.get_by_id(submission.contribution).await {
        Ok(c) => c,
        Err(e) => return error_response(e, actix_web::http::StatusCode::INTERNAL_SERVER_ERROR),
    };
    if !match membership_repo.exists(user.sub, id).await {
        Ok(f) => f,
        Err(_e) => return HttpResponse::InternalServerError().finish(),
    } {
        return HttpResponse::Forbidden().finish();
    }
    match repo.delete(id).await {
        Ok(()) => HttpResponse::NoContent().finish(),
        Err(SubmissionRepositoryError::NotFound) => error_response(
            "Submission not found",
            actix_web::http::StatusCode::NOT_FOUND,
        ),
        Err(e) => error_response(e, actix_web::http::StatusCode::INTERNAL_SERVER_ERROR),
    }
}

// ============ Route Configuration ============

pub fn configure_routes(cfg: &mut web::ServiceConfig) {
    cfg.service(create_contribution)
        .service(get_contribution)
        .service(list_contributions)
        .service(list_contributions_by_community)
        .service(update_contribution)
        .service(delete_contribution)
        .service(create_submission)
        .service(get_submission)
        .service(list_submissions)
        .service(list_submissions_by_contribution)
        .service(list_submissions_by_member)
        .service(delete_submission);
}
