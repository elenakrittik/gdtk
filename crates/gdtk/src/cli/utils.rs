use cliui::Prompt;
use gdtk_gvm::{
    VersionManager, online::fetch_versions, types::LocalVersion, utils::coerce_version,
    version::OnlineVersion, versions::Versioning,
};

use crate::cli::{missing, unknown};

/// The special version argument value that selects the newest version.
pub const LATEST: &str = "latest";

#[extend::ext(name = ParserExt)]
pub impl tapcli::Parser {
    fn next_value(&mut self) -> anyhow::Result<String> {
        Ok(match self.next_value_maybe()? {
            Some(value) => value,
            None => missing!("a value"),
        })
    }

    fn next_value_maybe(&mut self) -> anyhow::Result<Option<String>> {
        loop {
            match self.next() {
                Some(tapcli::Arg::EndOfOptions) => continue,
                Some(tapcli::Arg::Value(value)) => return Ok(Some(value)),
                None => return Ok(None),
                other => unknown!(other),
            }
        }
    }
}

/// Returns whether `spec` is the special [`LATEST`] version value.
pub fn is_latest(spec: &str) -> bool {
    spec.eq_ignore_ascii_case(LATEST)
}

/// Resolve a version argument against the installed versions.
///
/// An exact or prefix match (e.g. `4.3` matching `4.3-stable`) is selected
/// automatically when unambiguous; otherwise the user is prompted to choose.
/// The [`LATEST`] value selects the newest installed version.
pub fn resolve_local_version<'a>(
    manager: &'a VersionManager,
    spec: &str,
) -> anyhow::Result<&'a LocalVersion> {
    ensure_versions_installed(manager)?;

    if is_latest(spec) {
        return latest_local(manager.installed())
            .ok_or_else(|| anyhow::anyhow!("No versions installed."));
    }

    let matches = coerce_version(spec, manager.installed().iter().collect::<Vec<_>>())?;

    if matches.is_empty() {
        anyhow::bail!("No installed Godot version matches `{spec}`.");
    }

    choose_version("Select version", matches)
}

/// Resolve a version argument against the versions available online.
///
/// An exact or prefix match (e.g. `4.3` matching `4.3-stable`) is selected
/// automatically when unambiguous; otherwise the user is prompted to choose.
/// The [`LATEST`] value selects the newest stable version.
pub fn resolve_online_version(spec: &str) -> anyhow::Result<OnlineVersion> {
    let available = fetch_versions()?;

    if is_latest(spec) {
        return latest_stable(&available)
            .cloned()
            .ok_or_else(|| anyhow::anyhow!("No stable Godot versions found."));
    }

    let matches = coerce_version(spec, available)?;

    if matches.is_empty() {
        anyhow::bail!("No Godot version matches `{spec}`.");
    }

    choose_version("Select version", matches.iter().collect()).cloned()
}

/// Prompt the user to pick one of the installed versions.
pub fn prompt_local_version(manager: &VersionManager) -> anyhow::Result<&LocalVersion> {
    ensure_versions_installed(manager)?;

    prompt_version("Select version", manager.installed().iter().collect())
}

fn ensure_versions_installed(manager: &VersionManager) -> anyhow::Result<()> {
    if manager.is_empty() {
        anyhow::bail!("No versions installed. Install one with `gdtk godot install`!");
    }

    Ok(())
}

fn choose_version<'a, T: std::fmt::Display>(
    question: &'static str,
    mut matches: Vec<&'a T>,
) -> anyhow::Result<&'a T> {
    match matches.len() {
        0 => anyhow::bail!("No matching versions found."),
        1 => Ok(matches.pop().expect("the length is 1")),
        _ => prompt_version(question, matches),
    }
}

fn prompt_version<'a, T: std::fmt::Display>(
    question: &'static str,
    matches: Vec<&'a T>,
) -> anyhow::Result<&'a T> {
    match Prompt::builder()
        .with_question(question)
        .with_items(matches)
        .build()
        .interact()?
    {
        (Some(version), ()) => Ok(version),
        _ => anyhow::bail!("Command cancelled."),
    }
}

fn latest_local(versions: &[LocalVersion]) -> Option<&LocalVersion> {
    versions
        .iter()
        .max_by(|a, b| Versioning::new(&a.name).cmp(&Versioning::new(&b.name)))
}

fn latest_stable(versions: &[OnlineVersion]) -> Option<&OnlineVersion> {
    versions
        .iter()
        .filter(|version| !version.is_dev())
        .max_by(|a, b| a.as_ordered().cmp(b.as_ordered()))
}

#[cfg(test)]
mod tests {
    use gdtk_gvm::queries::releases::Release;

    use super::*;

    fn local(name: &str) -> LocalVersion {
        LocalVersion {
            name: name.to_owned(),
            path: String::new(),
            mono: false,
        }
    }

    fn online(name: &str, is_prerelease: bool) -> OnlineVersion {
        OnlineVersion::from(Release {
            tag_name: name.to_owned(),
            is_prerelease,
        })
    }

    #[test]
    fn latest_value_is_case_insensitive() {
        assert!(is_latest("latest"));
        assert!(is_latest("LATEST"));
        assert!(is_latest("Latest"));
        assert!(!is_latest("4.3-stable"));
    }

    #[test]
    fn version_arguments_match_by_prefix() {
        let versions = [
            local("4.3-stable"),
            local("4.3.1-stable"),
            local("4.4-dev1"),
        ];

        let matches = coerce_version("4.3", versions.iter().collect()).unwrap();

        assert_eq!(
            matches
                .iter()
                .map(|version| version.name.as_str())
                .collect::<Vec<_>>(),
            ["4.3-stable", "4.3.1-stable"]
        );

        assert!(
            coerce_version("5.0", versions.iter().collect())
                .unwrap()
                .is_empty()
        );
    }

    #[test]
    fn latest_local_version_wins_by_semver() {
        let versions = [
            local("4.3-stable"),
            local("4.4-dev1"),
            local("4.3.1-stable"),
        ];

        assert_eq!(
            latest_local(&versions).map(|version| version.name.as_str()),
            Some("4.4-dev1")
        );
    }

    #[test]
    fn latest_local_version_of_nothing_is_none() {
        assert!(latest_local(&[]).is_none());
    }

    #[test]
    fn latest_stable_skips_prereleases() {
        let versions = [
            online("4.4-dev1", true),
            online("4.3.1-stable", false),
            online("4.3-stable", false),
        ];

        assert_eq!(
            latest_stable(&versions).map(OnlineVersion::name),
            Some("4.3.1-stable")
        );
    }

    #[test]
    fn latest_stable_of_prereleases_only_is_none() {
        let versions = [online("4.4-dev1", true)];

        assert!(latest_stable(&versions).is_none());
    }
}
