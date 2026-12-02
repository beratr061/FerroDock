mod builds;
mod files;
mod settings;
mod shared_variables;

use axum::Router;
use axum::routing::{get, post};
use utoipa::OpenApi;

use self::builds::{__path_detect_build, __path_preview_compose};
use self::files::{__path_delete_file, __path_list_files, __path_read_file, __path_save_file};
use self::settings::{__path_get_deploy_settings, __path_replace_deploy_settings};
use self::shared_variables::{
    __path_list_shared_variables, __path_replace_shared_variables, __path_reveal_shared_variable,
};
use crate::dto::{
    ApplicationFileDto, BuildSuggestionDto, ComposePreviewDto, ContainerOptionsDto, DeployRequest,
    DeploySettingsDto, DetectBuildRequest, FileContentDto, SaveFileRequest, VariableScopeDto,
};
use crate::state::AppState;

#[derive(OpenApi)]
#[openapi(
    paths(
        detect_build,
        preview_compose,
        get_deploy_settings,
        replace_deploy_settings,
        list_files,
        save_file,
        delete_file,
        read_file,
        list_shared_variables,
        replace_shared_variables,
        reveal_shared_variable
    ),
    components(schemas(
        ApplicationFileDto,
        BuildSuggestionDto,
        ComposePreviewDto,
        DetectBuildRequest,
        ContainerOptionsDto,
        DeployRequest,
        DeploySettingsDto,
        FileContentDto,
        SaveFileRequest,
        VariableScopeDto
    ))
)]
pub(crate) struct DeliveryApi;

pub(crate) fn delivery_routes() -> Router<AppState> {
    Router::new()
        .route("/applications/detect-build", post(builds::detect_build))
        .route(
            "/applications/{id}/compose-preview",
            get(builds::preview_compose),
        )
        .route(
            "/applications/{id}/deploy-settings",
            get(settings::get_deploy_settings).put(settings::replace_deploy_settings),
        )
        .route(
            "/applications/{id}/files",
            get(files::list_files)
                .put(files::save_file)
                .delete(files::delete_file),
        )
        .route("/applications/{id}/files/read", post(files::read_file))
        .route(
            "/shared-variables",
            get(shared_variables::list_shared_variables)
                .put(shared_variables::replace_shared_variables),
        )
        .route(
            "/shared-variables/{key}/reveal",
            post(shared_variables::reveal_shared_variable),
        )
}
