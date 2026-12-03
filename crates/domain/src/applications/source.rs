use ferrodock_core::{AppError, AppResult};
use ferrodock_db::applications::{ApplicationRecord, GitSourceRecord, SourceRecord};
use ferrodock_infra::compose_file::ComposeFile;
use ferrodock_infra::docker::validate_image;
use ferrodock_infra::git::{validate_branch, validate_relative_path};

use super::model::{
    Application, BuildKind, BuildOptions, GitSource, Source, SourceInput, Strategy,
};

const DEFAULT_BRANCH: &str = "main";
const DEFAULT_CONTEXT: &str = ".";
const MAX_TARGET_LEN: usize = 64;

impl BuildKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Dockerfile => "dockerfile",
            Self::Compose => "compose",
            Self::Railpack => "railpack",
            Self::Nixpacks => "nixpacks",
            Self::Static => "static",
        }
    }

    fn default_path(self) -> &'static str {
        match self {
            Self::Dockerfile => "Dockerfile",
            Self::Compose => "docker-compose.yml",
            Self::Railpack | Self::Nixpacks | Self::Static => ".",
        }
    }

    pub fn parse(value: &str) -> AppResult<Self> {
        match value {
            "dockerfile" => Ok(Self::Dockerfile),
            "compose" => Ok(Self::Compose),
            "railpack" => Ok(Self::Railpack),
            "nixpacks" => Ok(Self::Nixpacks),
            "static" => Ok(Self::Static),
            _ => Err(AppError::validation("BUILD_KIND_INVALID")),
        }
    }
}

impl Strategy {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Recreate => "recreate",
            Self::BlueGreen => "blue_green",
        }
    }

    fn parse(value: &str) -> AppResult<Self> {
        match value {
            "recreate" => Ok(Self::Recreate),
            "blue_green" => Ok(Self::BlueGreen),
            _ => Err(AppError::validation("STRATEGY_INVALID")),
        }
    }
}

fn trimmed_or(value: Option<&str>, fallback: &str) -> String {
    value
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .unwrap_or(fallback)
        .to_owned()
}

fn clean_target(target: Option<&str>) -> AppResult<Option<String>> {
    let Some(target) = target.map(str::trim).filter(|target| !target.is_empty()) else {
        return Ok(None);
    };
    let valid = target.len() <= MAX_TARGET_LEN
        && target.starts_with(|c: char| c.is_ascii_alphanumeric())
        && target
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '-'));
    if valid {
        Ok(Some(target.to_owned()))
    } else {
        Err(AppError::validation("BUILD_TARGET_INVALID"))
    }
}

fn applicable_options(kind: BuildKind, options: &BuildOptions) -> AppResult<BuildOptions> {
    let target = (kind == BuildKind::Dockerfile)
        .then_some(options.target.as_deref())
        .flatten();
    Ok(BuildOptions {
        target: clean_target(target)?,
        submodules: options.submodules,
        spa: options.spa && kind == BuildKind::Static,
        isolated: options.isolated && kind == BuildKind::Compose,
    })
}

pub(super) fn validate_source(input: &SourceInput) -> AppResult<Source> {
    match input {
        SourceInput::Image(image) => {
            let image = image.trim();
            validate_image(image)?;
            Ok(Source::Image(image.to_owned()))
        }
        SourceInput::Git(git) => {
            let url = git.url.trim().to_owned();
            ferrodock_infra::git::parse_repository_url(&url)?;
            let branch = trimmed_or(git.branch.as_deref(), DEFAULT_BRANCH);
            validate_branch(&branch)?;
            let build_path = trimmed_or(git.build_path.as_deref(), git.build_kind.default_path());
            let build_context = trimmed_or(git.build_context.as_deref(), DEFAULT_CONTEXT);
            validate_relative_path(&build_path)?;
            validate_relative_path(&build_context)?;
            Ok(Source::Git(GitSource {
                url,
                branch,
                build_kind: git.build_kind,
                build_path,
                build_context,
                options: applicable_options(git.build_kind, &git.options)?,
                connection_id: git.connection_id,
            }))
        }
        SourceInput::Compose(compose) => {
            ComposeFile::parse(&compose.content)?.layout()?;
            Ok(Source::Compose(compose.clone()))
        }
    }
}

pub(super) fn to_record(source: &Source) -> SourceRecord {
    match source {
        Source::Image(image) => SourceRecord::Image(image.clone()),
        Source::Compose(compose) => SourceRecord::Compose(compose.clone()),
        Source::Git(git) => SourceRecord::Git(GitSourceRecord {
            url: git.url.clone(),
            branch: git.branch.clone(),
            build_kind: git.build_kind.as_str().to_owned(),
            build_path: git.build_path.clone(),
            build_context: git.build_context.clone(),
            options: git.options.clone(),
            connection_id: git.connection_id,
        }),
    }
}

fn from_record(source: SourceRecord) -> AppResult<Source> {
    Ok(match source {
        SourceRecord::Image(image) => Source::Image(image),
        SourceRecord::Compose(compose) => Source::Compose(compose),
        SourceRecord::Git(git) => Source::Git(GitSource {
            build_kind: BuildKind::parse(&git.build_kind)?,
            url: git.url,
            branch: git.branch,
            build_path: git.build_path,
            build_context: git.build_context,
            options: git.options,
            connection_id: git.connection_id,
        }),
    })
}

pub(super) fn parse_strategy(value: &str) -> AppResult<Strategy> {
    Strategy::parse(value)
}

impl TryFrom<ApplicationRecord> for Application {
    type Error = AppError;

    fn try_from(record: ApplicationRecord) -> AppResult<Self> {
        Ok(Self {
            strategy: Strategy::parse(&record.strategy)?,
            source: from_record(record.source)?,
            deploy_key: record.deploy_key.map(|key| key.public),
            id: record.id,
            environment_id: record.environment_id,
            project_id: record.project_id,
            server_id: record.server_id,
            name: record.name,
            slug: record.slug,
            description: record.description,
            compose_trusted: record.compose_trusted,
            request_log: record.request_log,
            tags: record.tags,
            preview_of: record.preview_of,
            created_at: record.created_at,
            updated_at: record.updated_at,
        })
    }
}
