use ferrodock_infra::git::{Survey, validate_relative_path};

use super::BuildSuggestion;
use crate::applications::model::BuildKind;

const MAX_DOCKERFILES: usize = 3;
const MAX_DOCKERFILE_DEPTH: usize = 2;
const DEFAULT_APP_PORT: u16 = 3000;
const STATIC_PORT: u16 = 80;
const COMPOSE_FILES: [&str; 4] = [
    "compose.yaml",
    "compose.yml",
    "docker-compose.yml",
    "docker-compose.yaml",
];
const MANIFESTS: [(&str, &str); 16] = [
    ("package.json", "Node.js"),
    ("deno.json", "Deno"),
    ("requirements.txt", "Python"),
    ("pyproject.toml", "Python"),
    ("Pipfile", "Python"),
    ("go.mod", "Go"),
    ("Cargo.toml", "Rust"),
    ("composer.json", "PHP"),
    ("index.php", "PHP"),
    ("Gemfile", "Ruby"),
    ("pom.xml", "Java"),
    ("build.gradle", "Java"),
    ("build.gradle.kts", "Java"),
    ("mix.exs", "Elixir"),
    ("gleam.toml", "Gleam"),
    ("build.zig", "Zig"),
];
const SITE_DIRECTORIES: [&str; 5] = ["", "public", "dist", "site", "docs"];

struct Root<'a> {
    prefix: String,
    files: Vec<&'a str>,
}

impl<'a> Root<'a> {
    fn new(files: &'a [String], directory: &str) -> Self {
        let prefix = match directory.trim_matches('/') {
            "" | "." => String::new(),
            directory => format!("{directory}/"),
        };
        let files = files
            .iter()
            .filter_map(|path| path.strip_prefix(prefix.as_str()))
            .collect();
        Self { prefix, files }
    }

    fn has(&self, name: &str) -> bool {
        self.files.contains(&name)
    }

    fn full(&self, path: &str) -> String {
        format!("{}{path}", self.prefix)
    }

    fn dockerfiles(&self) -> Vec<String> {
        let mut found: Vec<&str> = self
            .files
            .iter()
            .copied()
            .filter(|path| is_dockerfile(path))
            .filter(|path| path.matches('/').count() <= MAX_DOCKERFILE_DEPTH)
            .collect();
        found.sort_by_key(|path| (path.matches('/').count(), path.len(), *path));
        found
            .into_iter()
            .map(|path| self.full(path))
            .filter(|path| validate_relative_path(path).is_ok())
            .take(MAX_DOCKERFILES)
            .collect()
    }
}

fn is_dockerfile(path: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or(path);
    name == "Dockerfile"
        || (name.starts_with("Dockerfile.") && name != "Dockerfile.dockerignore")
        || name.ends_with(".Dockerfile")
}

fn exposed_port(dockerfile: &str) -> Option<u16> {
    let mut port = None;
    for line in dockerfile.lines() {
        let mut words = line.split_whitespace();
        let instruction = words.next().unwrap_or_default().to_ascii_uppercase();
        match instruction.as_str() {
            "FROM" => port = None,
            "EXPOSE" if port.is_none() => {
                port = words
                    .filter(|word| !word.ends_with("/udp"))
                    .find_map(|word| word.trim_end_matches("/tcp").parse().ok());
            }
            _ => {}
        }
    }
    port
}

pub(super) fn wanted_files(files: &[String], directory: &str) -> Vec<String> {
    Root::new(files, directory).dockerfiles()
}

fn suggestion(build_kind: BuildKind, build_path: String) -> BuildSuggestion {
    BuildSuggestion {
        build_kind,
        build_path,
        technology: None,
        port: None,
    }
}

fn from_source(root: &Root<'_>) -> Option<BuildSuggestion> {
    let dotnet = root
        .files
        .iter()
        .any(|path| path.ends_with(".csproj") && !path.contains('/'))
        .then_some(".NET");
    let technology = MANIFESTS
        .iter()
        .find(|(manifest, _)| root.has(manifest))
        .map(|(_, technology)| *technology)
        .or(dotnet)?;
    Some(BuildSuggestion {
        technology: Some(technology),
        port: Some(DEFAULT_APP_PORT),
        ..suggestion(BuildKind::Railpack, ".".to_owned())
    })
}

fn static_files(root: &Root<'_>) -> Option<BuildSuggestion> {
    let directory = SITE_DIRECTORIES.iter().find(|directory| {
        let index = format!("{directory}/index.html");
        root.has(index.trim_start_matches('/'))
    })?;
    let path = if directory.is_empty() { "." } else { directory };
    Some(BuildSuggestion {
        port: Some(STATIC_PORT),
        ..suggestion(BuildKind::Static, path.to_owned())
    })
}

pub(super) fn suggest(survey: &Survey, directory: &str) -> Vec<BuildSuggestion> {
    let root = Root::new(&survey.files, directory);
    let dockerfiles = survey
        .contents
        .iter()
        .map(|(path, content)| BuildSuggestion {
            port: exposed_port(content),
            ..suggestion(BuildKind::Dockerfile, path.clone())
        });
    let compose = COMPOSE_FILES
        .iter()
        .find(|name| root.has(name))
        .map(|name| suggestion(BuildKind::Compose, root.full(name)));
    let source = from_source(&root);
    let site = if source.is_none() {
        static_files(&root)
    } else {
        None
    };
    dockerfiles
        .chain(compose)
        .chain(source)
        .chain(site)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn survey(files: &[&str], contents: &[(&str, &str)]) -> Survey {
        let owned = |text: &&str| (*text).to_owned();
        Survey {
            files: files.iter().map(owned).collect(),
            contents: contents
                .iter()
                .map(|(path, content)| (owned(path), owned(content)))
                .collect(),
        }
    }

    fn kinds(found: &[BuildSuggestion]) -> Vec<(BuildKind, &str, Option<u16>)> {
        found
            .iter()
            .map(|item| (item.build_kind, item.build_path.as_str(), item.port))
            .collect()
    }

    #[test]
    fn prefers_a_dockerfile_and_reads_the_final_stage_port() {
        let dockerfile = "FROM node AS build\nEXPOSE 9229\nFROM nginx\nexpose 53/udp 8080/tcp\n";
        let repository = survey(
            &["Dockerfile", "docker-compose.yml", "package.json"],
            &[("Dockerfile", dockerfile)],
        );
        assert_eq!(
            kinds(&suggest(&repository, ".")),
            [
                (BuildKind::Dockerfile, "Dockerfile", Some(8080)),
                (BuildKind::Compose, "docker-compose.yml", None),
                (BuildKind::Railpack, ".", Some(3000)),
            ]
        );
    }

    #[test]
    fn looks_only_inside_the_chosen_directory() {
        let files = ["apps/web/package.json", "Dockerfile", "apps/web/Dockerfile"];
        let repository = survey(&files, &[]);
        assert_eq!(
            wanted_files(&repository.files, "apps/web"),
            ["apps/web/Dockerfile"]
        );
        let found = suggest(&repository, "apps/web");
        assert_eq!(
            found.first().and_then(|item| item.technology),
            Some("Node.js")
        );
    }

    #[test]
    fn plain_html_is_a_static_site() {
        let repository = survey(&["public/index.html", "README.md"], &[]);
        assert_eq!(
            kinds(&suggest(&repository, "")),
            [(BuildKind::Static, "public", Some(80))]
        );
        assert_eq!(suggest(&survey(&["README.md"], &[]), "").first(), None);
    }
}
