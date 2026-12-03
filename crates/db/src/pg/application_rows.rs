use ferrodock_core::{AppError, AppResult, ErrorKind, Id};
use sqlx::types::Json;
use time::OffsetDateTime;
use uuid::Uuid;

use crate::applications::{
    ApplicationRecord, BuildOptions, ComposeSource, DeployKeyRecord, GitSourceRecord, SourceRecord,
};

pub(super) struct ApplicationRow {
    pub(super) id: Uuid,
    pub(super) environment_id: Uuid,
    pub(super) project_id: Uuid,
    pub(super) name: String,
    pub(super) slug: String,
    pub(super) description: String,
    pub(super) source_kind: String,
    pub(super) git_url: Option<String>,
    pub(super) git_branch: Option<String>,
    pub(super) build_kind: Option<String>,
    pub(super) build_path: Option<String>,
    pub(super) build_context: Option<String>,
    pub(super) build_options: Json<BuildOptions>,
    pub(super) git_connection_id: Option<Uuid>,
    pub(super) image: Option<String>,
    pub(super) compose_content: Option<String>,
    pub(super) tags: Vec<String>,
    pub(super) deploy_key_public: Option<String>,
    pub(super) deploy_key_private_enc: Option<String>,
    pub(super) strategy: String,
    pub(super) active_container: Option<String>,
    pub(super) compose_trusted: bool,
    pub(super) request_log: bool,
    pub(super) server_id: Option<Uuid>,
    pub(super) preview_of: Option<Uuid>,
    pub(super) created_at: OffsetDateTime,
    pub(super) updated_at: OffsetDateTime,
}

#[derive(Default)]
pub(super) struct SourceColumns<'a> {
    pub(super) kind: &'static str,
    pub(super) git_url: Option<&'a str>,
    pub(super) git_branch: Option<&'a str>,
    pub(super) build_kind: Option<&'a str>,
    pub(super) build_path: Option<&'a str>,
    pub(super) build_context: Option<&'a str>,
    pub(super) build_options: Json<BuildOptions>,
    pub(super) connection_id: Option<Uuid>,
    pub(super) image: Option<&'a str>,
    pub(super) compose_content: Option<&'a str>,
}

pub(super) fn source_columns(source: &SourceRecord) -> SourceColumns<'_> {
    match source {
        SourceRecord::Git(git) => SourceColumns {
            kind: "git",
            git_url: Some(&git.url),
            git_branch: Some(&git.branch),
            build_kind: Some(&git.build_kind),
            build_path: Some(&git.build_path),
            build_context: Some(&git.build_context),
            build_options: Json(git.options.clone()),
            connection_id: git.connection_id.map(|id| id.as_uuid()),
            ..SourceColumns::default()
        },
        SourceRecord::Image(image) => SourceColumns {
            kind: "image",
            image: Some(image),
            ..SourceColumns::default()
        },
        SourceRecord::Compose(compose) => SourceColumns {
            kind: "compose",
            compose_content: Some(&compose.content),
            build_options: Json(BuildOptions {
                isolated: compose.isolated,
                ..BuildOptions::default()
            }),
            ..SourceColumns::default()
        },
    }
}

fn invalid_row() -> AppError {
    AppError::new(ErrorKind::Internal, "APPLICATION_ROW_INVALID")
}

fn git_source(row: &mut ApplicationRow) -> Option<SourceRecord> {
    Some(SourceRecord::Git(GitSourceRecord {
        url: row.git_url.take()?,
        branch: row.git_branch.take()?,
        build_kind: row.build_kind.take()?,
        build_path: row.build_path.take()?,
        build_context: row.build_context.take()?,
        options: std::mem::take(&mut row.build_options.0),
        connection_id: row.git_connection_id.map(Id::from),
    }))
}

impl TryFrom<ApplicationRow> for ApplicationRecord {
    type Error = AppError;

    fn try_from(mut row: ApplicationRow) -> AppResult<Self> {
        let source = match row.source_kind.as_str() {
            "git" => git_source(&mut row),
            "image" => row.image.take().map(SourceRecord::Image),
            "compose" => row.compose_content.take().map(|content| {
                SourceRecord::Compose(ComposeSource {
                    content,
                    isolated: row.build_options.isolated,
                })
            }),
            _ => None,
        }
        .ok_or_else(invalid_row)?;
        let deploy_key = match (row.deploy_key_public, row.deploy_key_private_enc) {
            (Some(public), Some(private_enc)) => Some(DeployKeyRecord {
                public,
                private_enc,
            }),
            _ => None,
        };
        Ok(Self {
            id: row.id.into(),
            environment_id: row.environment_id.into(),
            project_id: row.project_id.into(),
            name: row.name,
            slug: row.slug,
            description: row.description,
            source,
            deploy_key,
            strategy: row.strategy,
            active_container: row.active_container,
            compose_trusted: row.compose_trusted,
            request_log: row.request_log,
            tags: row.tags,
            server_id: row.server_id.map(Id::from),
            preview_of: row.preview_of.map(Id::from),
            created_at: row.created_at,
            updated_at: row.updated_at,
        })
    }
}

pub(super) fn into_records(rows: Vec<ApplicationRow>) -> AppResult<Vec<ApplicationRecord>> {
    rows.into_iter().map(ApplicationRecord::try_from).collect()
}
