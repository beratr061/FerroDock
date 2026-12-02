use ferrodock_core::AppResult;

use super::{Recipe, Workspace, write_recipe};

const SERVER_IMAGE: &str = "nginx:1.31-alpine";
const SERVER_CONFIG: &str = r"server {
    listen 80;
    listen [::]:80;
    root /usr/share/nginx/html;
    absolute_redirect off;
    server_tokens off;
    gzip on;
    gzip_vary on;
    gzip_types text/css application/javascript application/json image/svg+xml text/plain application/xml application/wasm;
    error_page 404 /404.html;
    location ~ /\.(?!well-known/) {
        return 404;
    }
    location / {
        try_files $uri $uri/index.html $uri.html __FALLBACK__;
    }
}";

fn render(publish_directory: &str, spa: bool) -> String {
    let fallback = if spa { "/index.html" } else { "=404" };
    let config = SERVER_CONFIG.replace("__FALLBACK__", fallback);
    format!(
        "# syntax=docker/dockerfile:1\n\
         FROM {SERVER_IMAGE}\n\
         RUN rm -rf /usr/share/nginx/html/*\n\
         COPY <<'FERRODOCK_CONFIG' /etc/nginx/conf.d/default.conf\n\
         {config}\n\
         FERRODOCK_CONFIG\n\
         COPY [\"{publish_directory}/\", \"/usr/share/nginx/html/\"]\n"
    )
}

pub async fn static_site(
    workspace: Workspace<'_>,
    publish_directory: &str,
    spa: bool,
) -> AppResult<Recipe> {
    let document = render(publish_directory, spa);
    Ok(Recipe {
        dockerfile: write_recipe(workspace.scratch, "static.Dockerfile", &document).await?,
        arguments: Vec::new(),
        secrets: Vec::new(),
        drops_labels: false,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn single_page_sites_fall_back_to_the_index() {
        assert!(render("dist", true).contains("$uri.html /index.html;"));
        assert!(render("dist", false).contains("$uri.html =404;"));
        assert!(render("dist", false).contains("COPY [\"dist/\""));
    }
}
