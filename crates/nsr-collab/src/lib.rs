//! Neon Signal Records — collaboration / share stubs.
//!
//! Export project JSON and invite placeholders. No network backend yet.

use nsr_core::Project;
use serde::{Deserialize, Serialize};
use thiserror::Error;
use uuid::Uuid;

#[derive(Debug, Error)]
pub enum CollabError {
    #[error("io: {0}")]
    Io(#[from] std::io::Error),
    #[error("project: {0}")]
    Project(#[from] nsr_core::ProjectError),
    #[error("invite not implemented: {0}")]
    InviteStub(String),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ShareBundle {
    pub project_name: String,
    pub exported_at_unix: u64,
    pub project_json: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Invite {
    pub id: Uuid,
    pub project_name: String,
    pub email: String,
    pub role: CollaboratorRole,
    pub status: InviteStatus,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CollaboratorRole {
    Viewer,
    Editor,
    Teacher,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum InviteStatus {
    Pending,
    Accepted,
    Revoked,
}

/// Export a project to a shareable JSON bundle on disk.
pub fn export_project(project: &Project, path: &std::path::Path) -> Result<ShareBundle, CollabError> {
    let project_json = project.to_json()?;
    let bundle = ShareBundle {
        project_name: project.name.clone(),
        exported_at_unix: std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0),
        project_json,
    };
    let s = serde_json::to_string_pretty(&bundle).map_err(nsr_core::ProjectError::from)?;
    std::fs::write(path, s)?;
    log::info!("nsr-collab: exported {} → {}", project.name, path.display());
    Ok(bundle)
}

/// Load a share bundle and deserialize the inner project.
pub fn import_project(path: &std::path::Path) -> Result<Project, CollabError> {
    let s = std::fs::read_to_string(path)?;
    let bundle: ShareBundle = serde_json::from_str(&s).map_err(nsr_core::ProjectError::from)?;
    Ok(Project::from_json(&bundle.project_json)?)
}

/// Placeholder invite — logs and returns a pending invite; no email is sent.
pub fn invite_collaborator(
    project: &Project,
    email: impl Into<String>,
    role: CollaboratorRole,
) -> Result<Invite, CollabError> {
    let email = email.into();
    if !email.contains('@') {
        return Err(CollabError::InviteStub("invalid email".into()));
    }
    let invite = Invite {
        id: Uuid::new_v4(),
        project_name: project.name.clone(),
        email: email.clone(),
        role,
        status: InviteStatus::Pending,
    };
    log::info!(
        "nsr-collab: invite stub → {} as {:?} on {}",
        email,
        role,
        project.name
    );
    Ok(invite)
}
