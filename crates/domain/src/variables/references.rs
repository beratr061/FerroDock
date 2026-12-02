use std::collections::HashMap;

use ferrodock_core::{AppError, AppResult};

const OPEN: &str = "${{";
const CLOSE: &str = "}}";
const ESCAPE: char = '$';
const MAX_EXPANDED_LEN: usize = 128 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Plain {
    pub value: String,
    pub secret: bool,
}

pub type Values = HashMap<String, Plain>;

#[derive(Debug, Default)]
pub struct SharedValues {
    pub organization: Values,
    pub project: Values,
    pub environment: Values,
}

struct Resolver<'a> {
    own: &'a Values,
    shared: &'a SharedValues,
    resolved: Values,
    visiting: Vec<String>,
}

fn failure(code: &'static str, reference: &str) -> AppError {
    AppError::validation(code).with_param("reference", reference)
}

impl Resolver<'_> {
    fn lookup(&mut self, reference: &str) -> AppResult<Plain> {
        let shared = match reference.split_once('.') {
            None => return self.own_value(reference),
            Some(("organization", key)) => self.shared.organization.get(key),
            Some(("project", key)) => self.shared.project.get(key),
            Some(("environment", key)) => self.shared.environment.get(key),
            Some(_) => None,
        };
        shared
            .cloned()
            .ok_or_else(|| failure("VARIABLE_REFERENCE_UNKNOWN", reference))
    }

    fn own_value(&mut self, key: &str) -> AppResult<Plain> {
        if let Some(done) = self.resolved.get(key) {
            return Ok(done.clone());
        }
        let own = self.own;
        let raw = own
            .get(key)
            .ok_or_else(|| failure("VARIABLE_REFERENCE_UNKNOWN", key))?;
        if self.visiting.iter().any(|name| name == key) {
            return Err(failure("VARIABLE_REFERENCE_CYCLE", key));
        }
        self.visiting.push(key.to_owned());
        let expanded = self.expand(raw)?;
        self.visiting.pop();
        self.resolved.insert(key.to_owned(), expanded.clone());
        Ok(expanded)
    }

    fn expand(&mut self, raw: &Plain) -> AppResult<Plain> {
        let mut value = String::with_capacity(raw.value.len());
        let mut secret = raw.secret;
        let mut rest = raw.value.as_str();
        while let Some(start) = rest.find(OPEN) {
            let (before, from_open) = rest.split_at(start);
            let Some(end) = from_open.find(CLOSE) else {
                break;
            };
            let (reference, after) = from_open.split_at(end + CLOSE.len());
            if let Some(kept) = before.strip_suffix(ESCAPE) {
                value.push_str(kept);
                value.push_str(reference);
            } else {
                let found = self.lookup(reference[OPEN.len()..end].trim())?;
                value.push_str(before);
                value.push_str(&found.value);
                secret |= found.secret;
            }
            if value.len() > MAX_EXPANDED_LEN {
                return Err(AppError::validation("VARIABLE_EXPANSION_TOO_LONG")
                    .with_param("max", MAX_EXPANDED_LEN));
            }
            rest = after;
        }
        value.push_str(rest);
        Ok(Plain { value, secret })
    }
}

pub fn resolve(own: &Values, shared: &SharedValues) -> AppResult<Values> {
    let mut resolver = Resolver {
        own,
        shared,
        resolved: Values::new(),
        visiting: Vec::new(),
    };
    for key in own.keys() {
        resolver
            .own_value(key)
            .map_err(|error| error.with_param("key", key.as_str()))?;
    }
    Ok(resolver.resolved)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn values(entries: &[(&str, &str, bool)]) -> Values {
        entries
            .iter()
            .map(|(key, value, secret)| {
                let plain = Plain {
                    value: (*value).to_owned(),
                    secret: *secret,
                };
                ((*key).to_owned(), plain)
            })
            .collect()
    }

    fn shared() -> SharedValues {
        SharedValues {
            project: values(&[("DB", "db.internal", false), ("PASS", "s3cret", true)]),
            environment: values(&[("NAME", "staging", false)]),
            ..SharedValues::default()
        }
    }

    #[test]
    fn expands_shared_and_own_references() -> AppResult<()> {
        let own = values(&[
            (
                "URL",
                "pg://u:${{project.PASS}}@${{ project.DB }}/${{environment.NAME}}",
                false,
            ),
            ("COPY", "${{URL}}?x=1", false),
            ("PLAIN", "a ${HOME} b", false),
        ]);
        let resolved = resolve(&own, &shared())?;
        assert_eq!(resolved["URL"].value, "pg://u:s3cret@db.internal/staging");
        assert!(resolved["URL"].secret && resolved["COPY"].secret);
        assert_eq!(
            resolved["COPY"].value,
            "pg://u:s3cret@db.internal/staging?x=1"
        );
        assert_eq!(resolved["PLAIN"].value, "a ${HOME} b");
        Ok(())
    }

    #[test]
    fn keeps_escaped_and_unclosed_text() -> AppResult<()> {
        let own = values(&[
            ("A", "$${{ github.sha }} then ${{project.DB}}", false),
            ("B", "${{open", false),
        ]);
        let resolved = resolve(&own, &shared())?;
        assert_eq!(resolved["A"].value, "${{ github.sha }} then db.internal");
        assert_eq!(resolved["B"].value, "${{open");
        Ok(())
    }

    #[test]
    fn stops_on_unknown_and_circular_references() {
        let code = |own: &Values| resolve(own, &shared()).err().map(|error| error.code());
        let unknown = values(&[("A", "${{project.MISSING}}", false)]);
        assert_eq!(code(&unknown), Some("VARIABLE_REFERENCE_UNKNOWN"));
        let scope = values(&[("A", "${{team.DB}}", false)]);
        assert_eq!(code(&scope), Some("VARIABLE_REFERENCE_UNKNOWN"));
        let cycle = values(&[("A", "${{B}}", false), ("B", "${{A}}", false)]);
        assert_eq!(code(&cycle), Some("VARIABLE_REFERENCE_CYCLE"));
    }
}
