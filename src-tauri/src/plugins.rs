use crate::{
    archive,
    models::{err, Result},
    store::Store,
};
use base64::{engine::general_purpose::STANDARD as BASE64, Engine as _};
use reqwest::{header, StatusCode, Url};
use rusqlite::{params, Connection, OptionalExtension, TransactionBehavior};
use semver::Version;
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    fs::File,
    io::{Cursor, Read},
    sync::Mutex,
    time::{Duration, Instant},
};
use tauri::{AppHandle, Manager, State, WebviewWindow};

mod legacy_storage;
mod manifest;
pub(crate) mod tag_actions;
pub(crate) mod tag_projection;
mod wasm;
mod web_session;

const ASSET: &str = "anser-plugin.zip";
const MAX_ZIP: usize = 5 * 1024 * 1024;
const MAX_MANIFEST: usize = 64 * 1024;
const MAX_MODULE: usize = 3 * 1024 * 1024;
const PAGE_SIZE: u32 = 24;
const CANDIDATE_TTL: Duration = Duration::from_secs(600);
const COMMUNITY_TTL: Duration = Duration::from_secs(300);
const UPDATE_CHECK_TTL: Duration = Duration::from_secs(300);
const BAD_PACKAGE: &str = "plugin.invalidPackage";
const BAD_SOURCE: &str = "plugin.invalidSource";
const SOURCE_CHANGED: &str = "plugin.sourceChanged";
const UNAVAILABLE: &str = "plugin.unavailable";
const STALE: &str = "plugin.stale";
const NETWORK: &str = "plugin.network";
const RATE_LIMIT: &str = "plugin.rateLimit";
const STORAGE: &str = "plugin.storage";

type Text = BTreeMap<String, String>;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
enum Contribution {
    SettingsPanel {
        content: Text,
    },
    #[serde(rename = "retiredPanel", alias = "neteaseTags")]
    LegacyPanel {
        sections: Vec<String>,
    },
    WebTagProvider {
        configuration: manifest::WebTagProvider,
    },
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Manifest {
    schema_version: u32,
    api_version: u32,
    id: String,
    name: Text,
    description: Text,
    version: String,
    min_app_version: String,
    permissions: Vec<String>,
    contributes: Contribution,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
enum Source {
    Github {
        repo: String,
        repo_id: u64,
        owner_id: u64,
        release_id: u64,
        asset_id: u64,
    },
    Local,
}
impl Source {
    fn same_repository(&self, other: &Self) -> bool {
        match (self, other) {
            (
                Self::Github {
                    repo_id, owner_id, ..
                },
                Self::Github {
                    repo_id: other_repo,
                    owner_id: other_owner,
                    ..
                },
            ) => repo_id == other_repo && owner_id == other_owner,
            (Self::Local, Self::Local) => true,
            _ => false,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct Package {
    manifest: Manifest,
    source: Source,
    digest: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    module: String,
}

impl Package {
    fn summary(&self) -> Self {
        Self {
            manifest: self.manifest.clone(),
            source: self.source.clone(),
            digest: self.digest.clone(),
            module: String::new(),
        }
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
struct Record {
    generation: String,
    enabled: bool,
    current: Option<Package>,
    previous: Option<Package>,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Installed {
    package: Package,
    enabled: bool,
    previous_version: Option<String>,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct InstalledPlugins {
    items: Vec<Installed>,
}
#[derive(Serialize)]
pub(crate) struct Prepared {
    token: String,
    package: Package,
    update: bool,
}
struct Candidate {
    package: Package,
    expected_generation: Option<String>,
    expires: Instant,
}
#[derive(Default)]
pub(crate) struct PluginSession {
    tag_operations: Mutex<HashSet<(String, String)>>,
    candidates: Mutex<HashMap<String, Candidate>>,
    community: Mutex<HashMap<(String, u32), (Instant, CommunityPage)>>,
    update_versions: Mutex<HashMap<(u64, u64), (Instant, Version)>>,
}

pub(crate) fn initialize(db: &Connection) -> Result<()> {
    db.execute_batch(
        "CREATE TABLE IF NOT EXISTS desktop_plugins(id TEXT PRIMARY KEY, data TEXT NOT NULL);
         CREATE TABLE IF NOT EXISTS desktop_plugin_runtime(
            id TEXT PRIMARY KEY, generation TEXT NOT NULL, enabled INTEGER NOT NULL,
            contribution TEXT NOT NULL
         );
         INSERT OR IGNORE INTO desktop_plugin_runtime(id,generation,enabled,contribution)
         SELECT id,json_extract(data,'$.generation'),json_extract(data,'$.enabled'),
            COALESCE(json_extract(data,'$.current.manifest.contributes.kind'),'')
         FROM desktop_plugins WHERE NOT EXISTS(SELECT 1 FROM desktop_plugin_runtime r WHERE r.id=desktop_plugins.id);",
    )
    .map_err(err)?;
    tag_actions::initialize(db)?;
    tag_projection::initialize(db)?;
    legacy_storage::migrate(db)?;
    tag_projection::repair_unconfirmed_visibility(db)
}
fn record(db: &Connection, id: &str) -> Result<Option<Record>> {
    let row: Option<String> = db
        .query_row(
            "SELECT data FROM desktop_plugins WHERE id=?1",
            [id],
            |row| row.get(0),
        )
        .optional()
        .map_err(|_| STORAGE)?;
    row.map(|data| serde_json::from_str(&data).map_err(|_| STORAGE.into()))
        .transpose()
}
fn save(db: &Connection, id: &str, item: &Record) -> Result<()> {
    let data = serde_json::to_string(item).map_err(|_| STORAGE)?;
    db.execute(
        "INSERT INTO desktop_plugins(id, data) VALUES(?1, ?2)
         ON CONFLICT(id) DO UPDATE SET data=excluded.data",
        params![id, data],
    )
    .map_err(|_| STORAGE)?;
    let contribution = match item
        .current
        .as_ref()
        .map(|package| &package.manifest.contributes)
    {
        Some(Contribution::WebTagProvider { .. }) => "webTagProvider",
        Some(Contribution::SettingsPanel { .. }) => "settingsPanel",
        _ => "",
    };
    db.execute(
        "INSERT INTO desktop_plugin_runtime(id,generation,enabled,contribution) VALUES(?1,?2,?3,?4)
         ON CONFLICT(id) DO UPDATE SET generation=excluded.generation,enabled=excluded.enabled,contribution=excluded.contribution",
        params![id,item.generation,item.enabled,contribution],
    ).map_err(|_| STORAGE)?;
    Ok(())
}

fn require_main(window: &WebviewWindow) -> Result<()> {
    if window.label() == "main" {
        Ok(())
    } else {
        Err(UNAVAILABLE.into())
    }
}
fn validate_text(value: &Text, limit: usize) -> bool {
    value.contains_key("en")
        && value.len() <= 2
        && value.iter().all(|(locale, text)| {
            matches!(locale.as_str(), "en" | "zh-CN")
                && !text.trim().is_empty()
                && text.len() <= limit
                && !text.chars().any(|c| c.is_control() && c != '\n')
        })
}
fn version(value: &str) -> Result<Version> {
    let version = Version::parse(value).map_err(|_| BAD_PACKAGE)?;
    if version.pre.is_empty() && version.build.is_empty() {
        Ok(version)
    } else {
        Err(BAD_PACKAGE.into())
    }
}
fn valid_id(id: &str) -> bool {
    id.len() <= 96
        && id.split('.').count() >= 3
        && id.split('.').all(|part| {
            part.starts_with(|c: char| c.is_ascii_lowercase())
                && part
                    .as_bytes()
                    .last()
                    .is_some_and(u8::is_ascii_alphanumeric)
                && part
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        })
}
fn validate_manifest(manifest: &Manifest) -> Result<()> {
    let required_api = match &manifest.contributes {
        Contribution::WebTagProvider { .. } => 2,
        _ => 1,
    };
    if manifest.schema_version != 1 || manifest.api_version != required_api {
        return Err("plugin.incompatible".into());
    }
    if version(&manifest.min_app_version)? > version(env!("CARGO_PKG_VERSION"))? {
        return Err("plugin.incompatible".into());
    }
    version(&manifest.version)?;
    if !valid_id(&manifest.id)
        || !validate_text(&manifest.name, 120)
        || !validate_text(&manifest.description, 1024)
    {
        return Err(BAD_PACKAGE.into());
    }
    match &manifest.contributes {
        Contribution::SettingsPanel { content }
            if manifest.permissions.is_empty() && validate_text(content, 8192) =>
        {
            Ok(())
        }
        Contribution::WebTagProvider { configuration } => {
            configuration.validate(&manifest.permissions)
        }
        Contribution::LegacyPanel { .. } => Err("plugin.incompatible".into()),
        _ => Err(BAD_PACKAGE.into()),
    }
}

fn read_package(bytes: Vec<u8>, source: Source, tag: Option<&str>) -> Result<Package> {
    if bytes.len() > MAX_ZIP {
        return Err(BAD_PACKAGE.into());
    }
    let digest = archive::digest(&bytes);
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).map_err(|_| BAD_PACKAGE)?;
    if zip.is_empty() || zip.len() > 3 {
        return Err(BAD_PACKAGE.into());
    }
    let mut manifest = None;
    let mut module = Vec::new();
    let mut names = HashSet::new();
    for index in 0..zip.len() {
        let file = zip.by_index(index).map_err(|_| BAD_PACKAGE)?;
        let kind = match file.name() {
            "plugin.json" => "plugin.json",
            "module.wasm" => "module.wasm",
            "LICENSE" => "LICENSE",
            _ => return Err(BAD_PACKAGE.into()),
        };
        let limit = if kind == "module.wasm" {
            MAX_MODULE
        } else {
            MAX_MANIFEST
        };
        if !file.is_file()
            || !names.insert(file.name().to_owned())
            || file
                .unix_mode()
                .is_some_and(|mode| !matches!(mode & 0o170000, 0 | 0o100000))
            || file.size() > limit as u64
        {
            return Err(BAD_PACKAGE.into());
        }
        let mut data = Vec::new();
        file.take(limit as u64 + 1)
            .read_to_end(&mut data)
            .map_err(|_| BAD_PACKAGE)?;
        if data.len() > limit {
            return Err(BAD_PACKAGE.into());
        }
        match kind {
            "plugin.json" => {
                manifest =
                    Some(serde_json::from_slice::<Manifest>(&data).map_err(|_| BAD_PACKAGE)?);
            }
            "module.wasm" => module = data,
            _ => {}
        }
    }
    let manifest = manifest.ok_or(BAD_PACKAGE)?;
    validate_manifest(&manifest)?;
    let needs_module = matches!(manifest.contributes, Contribution::WebTagProvider { .. });
    if needs_module != names.contains("module.wasm") {
        return Err(BAD_PACKAGE.into());
    }
    if needs_module {
        wasm::validate(&module)?;
    }
    if tag.is_some_and(|tag| tag.strip_prefix('v') != Some(manifest.version.as_str())) {
        return Err(BAD_PACKAGE.into());
    }
    Ok(Package {
        manifest,
        source,
        digest,
        module: BASE64.encode(module),
    })
}

fn repository(input: &str) -> Result<String> {
    let input = input.trim();
    let input = input.strip_prefix("https://github.com/").unwrap_or(input);
    let (owner, repo) = input
        .trim_end_matches('/')
        .split_once('/')
        .ok_or(BAD_SOURCE)?;
    if owner.is_empty()
        || owner.len() > 39
        || !owner
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-')
        || repo.is_empty()
        || repo.len() > 100
        || matches!(repo, "." | "..")
        || !repo
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
    {
        return Err(BAD_SOURCE.into());
    }
    Ok(format!("{owner}/{repo}"))
}

fn http_client() -> Result<reqwest::Client> {
    let mut builder = reqwest::Client::builder()
        .no_proxy()
        .redirect(reqwest::redirect::Policy::none())
        .connect_timeout(Duration::from_secs(8))
        .timeout(Duration::from_secs(20))
        .user_agent(concat!("Anser/", env!("CARGO_PKG_VERSION")));
    let (proxy, password) = crate::proxy::current().map_err(|_| NETWORK)?;
    if let Some(proxy) = proxy {
        builder = builder.proxy(crate::proxy::http_proxy(&proxy, &password).map_err(|_| NETWORK)?);
    }
    builder.build().map_err(|_| NETWORK.into())
}
fn status(response: &reqwest::Response) -> Result<()> {
    match response.status() {
        StatusCode::OK => Ok(()),
        StatusCode::NOT_FOUND => Err(UNAVAILABLE.into()),
        StatusCode::FORBIDDEN | StatusCode::TOO_MANY_REQUESTS => Err(RATE_LIMIT.into()),
        _ => Err(NETWORK.into()),
    }
}
async fn body(mut response: reqwest::Response, limit: usize, too_large: &str) -> Result<Vec<u8>> {
    if response
        .content_length()
        .is_some_and(|length| length > limit as u64)
    {
        return Err(too_large.into());
    }
    let mut data = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(|_| NETWORK)? {
        if data.len() + chunk.len() > limit {
            return Err(too_large.into());
        }
        data.extend_from_slice(&chunk);
    }
    Ok(data)
}
async fn github_json<T: DeserializeOwned>(request: reqwest::RequestBuilder) -> Result<T> {
    let response = request
        .header(header::ACCEPT, "application/vnd.github+json")
        .header("X-GitHub-Api-Version", "2022-11-28")
        .send()
        .await
        .map_err(|_| NETWORK)?;
    status(&response)?;
    serde_json::from_slice(&body(response, 2 * 1024 * 1024, NETWORK).await?)
        .map_err(|_| NETWORK.into())
}

#[derive(Deserialize)]
struct GitHubOwner {
    id: u64,
    login: String,
}
#[derive(Deserialize)]
struct GitHubRepo {
    id: u64,
    name: String,
    full_name: String,
    owner: GitHubOwner,
    description: Option<String>,
    private: bool,
    archived: bool,
}
#[derive(Deserialize)]
struct GitHubRelease {
    id: u64,
    tag_name: String,
    draft: bool,
    prerelease: bool,
    assets: Vec<GitHubAsset>,
}
#[derive(Deserialize)]
struct GitHubAsset {
    id: u64,
    name: String,
    size: usize,
    state: String,
    digest: Option<String>,
}

struct GitHubPluginRelease {
    repo: GitHubRepo,
    id: u64,
    tag: String,
    version: Version,
    asset_id: u64,
    size: usize,
    digest: String,
}

async fn latest_plugin_release(
    client: &reqwest::Client,
    repo: &str,
    expected: Option<&Source>,
) -> Result<GitHubPluginRelease> {
    let lookup = match expected {
        Some(Source::Github { repo_id, .. }) => format!("repositories/{repo_id}"),
        Some(Source::Local) => return Err(UNAVAILABLE.into()),
        _ => format!("repos/{}", repository(repo)?),
    };
    let repo: GitHubRepo =
        github_json(client.get(format!("https://api.github.com/{lookup}"))).await?;
    if repo.private || repo.archived {
        return Err(UNAVAILABLE.into());
    }
    let base = format!("https://api.github.com/repositories/{}", repo.id);
    if expected.is_some_and(|source| !matches!(source, Source::Github {repo_id, owner_id, ..} if *repo_id == repo.id && *owner_id == repo.owner.id)) {
        return Err(SOURCE_CHANGED.into());
    }
    let release: GitHubRelease = github_json(client.get(format!("{base}/releases/latest"))).await?;
    if release.draft || release.prerelease {
        return Err(UNAVAILABLE.into());
    }
    let version = version(release.tag_name.strip_prefix('v').ok_or(BAD_PACKAGE)?)?;
    let asset = release
        .assets
        .into_iter()
        .find(|asset| asset.name == ASSET && asset.state == "uploaded")
        .ok_or(UNAVAILABLE)?;
    if asset.size > MAX_ZIP {
        return Err(BAD_PACKAGE.into());
    }
    let digest = asset
        .digest
        .as_deref()
        .and_then(|value| value.strip_prefix("sha256:"))
        .filter(|value| {
            value.len() == 64
                && value
                    .bytes()
                    .all(|byte| byte.is_ascii_hexdigit() && !byte.is_ascii_uppercase())
        })
        .ok_or(BAD_PACKAGE)?;
    Ok(GitHubPluginRelease {
        repo,
        id: release.id,
        tag: release.tag_name,
        version,
        asset_id: asset.id,
        size: asset.size,
        digest: digest.to_owned(),
    })
}

async fn download(repo: &str, expected: Option<&Source>) -> Result<Package> {
    let client = http_client()?;
    let release = latest_plugin_release(&client, repo, expected).await?;
    let repo = &release.repo;
    let base = format!("https://api.github.com/repositories/{}", repo.id);
    let repository_name = repository(&repo.full_name)?;
    let mut response = client
        .get(format!(
            "https://github.com/{repository_name}/releases/download/{}/{ASSET}",
            release.tag
        ))
        .send()
        .await
        .map_err(|_| NETWORK)?;
    if response.status() == StatusCode::FOUND {
        let location = response
            .headers()
            .get(header::LOCATION)
            .and_then(|value| value.to_str().ok())
            .and_then(|value| Url::parse(value).ok())
            .filter(|url| {
                url.scheme() == "https"
                    && url.port().is_none()
                    && url.username().is_empty()
                    && url.password().is_none()
                    && matches!(
                        url.host_str(),
                        Some(
                            "release-assets.githubusercontent.com"
                                | "objects.githubusercontent.com"
                                | "github-releases.githubusercontent.com"
                        )
                    )
            })
            .ok_or(NETWORK)?;
        response = client.get(location).send().await.map_err(|_| NETWORK)?;
    }
    status(&response)?;
    let bytes = body(response, MAX_ZIP, BAD_PACKAGE).await?;
    if bytes.len() != release.size || archive::digest(&bytes) != release.digest {
        return Err(BAD_PACKAGE.into());
    }
    let verified: GitHubRepo = github_json(client.get(&base)).await?;
    if verified.id != repo.id
        || verified.owner.id != repo.owner.id
        || verified.private
        || verified.archived
    {
        return Err(SOURCE_CHANGED.into());
    }
    read_package(
        bytes,
        Source::Github {
            repo: repository(&verified.full_name)?,
            repo_id: repo.id,
            owner_id: repo.owner.id,
            release_id: release.id,
            asset_id: release.asset_id,
        },
        Some(&release.tag),
    )
}

#[derive(Clone, Serialize)]
pub(crate) struct CommunityItem {
    repo: String,
    name: String,
    author: String,
    description: Option<String>,
}
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct CommunityPage {
    items: Vec<CommunityItem>,
    has_more: bool,
}
#[derive(Deserialize)]
struct SearchResults {
    total_count: u32,
    items: Vec<GitHubRepo>,
}

#[tauri::command]
pub(crate) async fn plugin_community(
    window: WebviewWindow,
    state: State<'_, PluginSession>,
    query: String,
    page: u32,
) -> Result<CommunityPage> {
    require_main(&window)?;
    let query: String = query
        .chars()
        .take(80)
        .map(|c| {
            if c.is_control() || matches!(c, ':' | '"') {
                ' '
            } else {
                c
            }
        })
        .collect();
    let key = (
        query.trim().to_owned(),
        page.clamp(1, 1000_u32.div_ceil(PAGE_SIZE)),
    );
    {
        let mut cache = state.community.lock().map_err(|_| STORAGE)?;
        cache.retain(|_, (expires, _)| *expires > Instant::now());
        if let Some((_, page)) = cache.get(&key) {
            return Ok(page.clone());
        }
    }
    let request = http_client()?
        .get("https://api.github.com/search/repositories")
        .query(&[
            (
                "q",
                format!("{} topic:anser-plugin is:public archived:false", key.0),
            ),
            ("sort", "stars".into()),
            ("page", key.1.to_string()),
            ("per_page", PAGE_SIZE.to_string()),
        ]);
    let results: SearchResults = github_json(request).await?;
    let page = CommunityPage {
        has_more: key.1 * PAGE_SIZE < results.total_count.min(1000),
        items: results
            .items
            .into_iter()
            .filter(|repo| !repo.private && !repo.archived && repository(&repo.full_name).is_ok())
            .map(|repo| CommunityItem {
                repo: repo.full_name,
                name: repo.name,
                author: repo.owner.login,
                description: repo.description,
            })
            .collect(),
    };
    let mut cache = state.community.lock().map_err(|_| STORAGE)?;
    if cache.len() >= 32 {
        cache.clear();
    }
    cache.insert(key, (Instant::now() + COMMUNITY_TTL, page.clone()));
    Ok(page)
}

fn check_update(package: &Package, current: &Package) -> Result<()> {
    if package.manifest.id != current.manifest.id
        || !package.source.same_repository(&current.source)
    {
        return Err(SOURCE_CHANGED.into());
    }
    match version(&package.manifest.version)?.cmp(&version(&current.manifest.version)?) {
        std::cmp::Ordering::Greater => Ok(()),
        std::cmp::Ordering::Equal if package.digest != current.digest => Err(SOURCE_CHANGED.into()),
        _ => Err("plugin.upToDate".into()),
    }
}

impl PluginSession {
    async fn available_update(&self, package: &Package) -> Result<Option<String>> {
        let Source::Github {
            repo_id, owner_id, ..
        } = &package.source
        else {
            return Ok(None);
        };
        let key = (*repo_id, *owner_id);
        let cached = {
            let mut updates = self.update_versions.lock().map_err(|_| STORAGE)?;
            let now = Instant::now();
            updates.retain(|_, (expires, _)| *expires > now);
            updates.get(&key).map(|(_, version)| version.clone())
        };
        let latest = match cached {
            Some(version) => version,
            None => {
                let release =
                    latest_plugin_release(&http_client()?, "", Some(&package.source)).await?;
                self.update_versions.lock().map_err(|_| STORAGE)?.insert(
                    key,
                    (Instant::now() + UPDATE_CHECK_TTL, release.version.clone()),
                );
                release.version
            }
        };
        Ok((latest > version(&package.manifest.version)?).then(|| latest.to_string()))
    }

    fn prepare(
        &self,
        store: &Store,
        package: Package,
        expected: Option<(&str, &str)>,
    ) -> Result<Prepared> {
        let existing = record(&*store.db()?, &package.manifest.id)?;
        if let Some((id, generation)) = expected {
            if id != package.manifest.id
                || existing
                    .as_ref()
                    .is_none_or(|item| item.generation != generation)
            {
                return Err(STALE.into());
            }
        }
        let current = existing.as_ref().and_then(|item| item.current.as_ref());
        if let Some(current) = current {
            check_update(&package, current)?;
        }
        let update = current.is_some();
        let token = uuid::Uuid::new_v4().to_string();
        let now = Instant::now();
        let mut candidates = self.candidates.lock().map_err(|_| STORAGE)?;
        candidates.retain(|_, candidate| candidate.expires > now);
        if candidates.len() >= 16 {
            return Err(STALE.into());
        }
        candidates.insert(
            token.clone(),
            Candidate {
                package: package.clone(),
                expected_generation: existing.map(|item| item.generation),
                expires: now + CANDIDATE_TTL,
            },
        );
        Ok(Prepared {
            token,
            package: package.summary(),
            update,
        })
    }

    fn commit(&self, store: &Store, token: &str, enabled: bool) -> Result<()> {
        let candidate = self
            .candidates
            .lock()
            .map_err(|_| STORAGE)?
            .remove(token)
            .ok_or(STALE)?;
        if candidate.expires <= Instant::now() {
            return Err(STALE.into());
        }
        let package = candidate.package;
        let id = package.manifest.id.clone();
        let mut db = store.db()?;
        let tx = db
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|_| STORAGE)?;
        let existing = record(&tx, &id)?;
        if existing.as_ref().map(|item| &item.generation) != candidate.expected_generation.as_ref()
        {
            return Err(STALE.into());
        }
        let previous = existing.as_ref().and_then(|item| item.current.clone());
        if let Some(current) = &previous {
            check_update(&package, current)?;
        }
        let enabled = if previous.is_some() {
            existing.as_ref().is_some_and(|item| item.enabled)
        } else {
            enabled
        };
        save(
            &tx,
            &id,
            &Record {
                generation: uuid::Uuid::new_v4().to_string(),
                enabled,
                current: Some(package),
                previous: previous.filter(|package| validate_manifest(&package.manifest).is_ok()),
            },
        )?;
        tag_projection::refresh(&tx, &id)?;
        tx.commit().map_err(|_| STORAGE.into())
    }
}

#[tauri::command]
pub(crate) async fn plugin_prepare_github(
    window: WebviewWindow,
    state: State<'_, crate::AppState>,
    session: State<'_, PluginSession>,
    repo: String,
) -> Result<Prepared> {
    require_main(&window)?;
    let package = download(&repo, None).await?;
    session.prepare(&state.store, package, None)
}
#[tauri::command]
pub(crate) async fn plugin_prepare_update(
    window: WebviewWindow,
    state: State<'_, crate::AppState>,
    session: State<'_, PluginSession>,
    id: String,
) -> Result<Prepared> {
    require_main(&window)?;
    let existing = record(&*state.store.db()?, &id)?.ok_or(UNAVAILABLE)?;
    let package = existing.current.ok_or(UNAVAILABLE)?;
    let candidate = download("", Some(&package.source)).await?;
    session.prepare(&state.store, candidate, Some((&id, &existing.generation)))
}

#[tauri::command]
pub(crate) async fn plugin_check_update(
    window: WebviewWindow,
    state: State<'_, crate::AppState>,
    session: State<'_, PluginSession>,
    id: String,
) -> Result<Option<String>> {
    require_main(&window)?;
    let existing = record(&*state.store.db()?, &id)?.ok_or(UNAVAILABLE)?;
    let package = existing.current.ok_or(UNAVAILABLE)?;
    session.available_update(&package).await
}

#[tauri::command]
pub(crate) async fn plugin_prepare_local(
    window: WebviewWindow,
    state: State<'_, crate::AppState>,
    session: State<'_, PluginSession>,
    path: String,
) -> Result<Prepared> {
    require_main(&window)?;
    let package = tauri::async_runtime::spawn_blocking(move || {
        let path = std::path::Path::new(&path);
        if !path.is_file() {
            return Err(BAD_PACKAGE.into());
        }
        let file = File::open(path).map_err(|_| BAD_PACKAGE)?;
        let metadata = file.metadata().map_err(|_| BAD_PACKAGE)?;
        if !metadata.is_file() || metadata.len() > MAX_ZIP as u64 {
            return Err(BAD_PACKAGE.into());
        }
        let mut data = Vec::new();
        file.take(MAX_ZIP as u64 + 1)
            .read_to_end(&mut data)
            .map_err(|_| BAD_PACKAGE)?;
        read_package(data, Source::Local, None)
    })
    .await
    .map_err(|_| STORAGE)??;
    session.prepare(&state.store, package, None)
}
#[tauri::command]
pub(crate) fn plugin_cancel(
    window: WebviewWindow,
    session: State<'_, PluginSession>,
    token: String,
) -> Result<()> {
    require_main(&window)?;
    session
        .candidates
        .lock()
        .map_err(|_| STORAGE)?
        .remove(&token);
    Ok(())
}
#[tauri::command]
pub(crate) async fn plugin_commit(
    window: WebviewWindow,
    state: State<'_, crate::AppState>,
    app: AppHandle,
    token: String,
    enabled: bool,
) -> Result<()> {
    require_main(&window)?;
    let store = state.store.clone();
    tauri::async_runtime::spawn_blocking(move || {
        app.state::<PluginSession>().commit(&store, &token, enabled)
    })
    .await
    .map_err(|_| STORAGE)?
}
fn installed(store: &Store) -> Result<InstalledPlugins> {
    let db = store.db()?;
    let mut query = db
        .prepare("SELECT data FROM desktop_plugins ORDER BY id")
        .map_err(|_| STORAGE)?;
    let mut rows = query.query([]).map_err(|_| STORAGE)?;
    let mut items = Vec::new();
    while let Some(row) = rows.next().map_err(|_| STORAGE)? {
        let data: String = row.get(0).map_err(|_| STORAGE)?;
        let item: Record = serde_json::from_str(&data).map_err(|_| STORAGE)?;
        if let Some(package) = item.current {
            items.push(Installed {
                enabled: item.enabled && validate_manifest(&package.manifest).is_ok(),
                package: package.summary(),
                previous_version: item.previous.map(|package| package.manifest.version),
            });
        }
    }
    Ok(InstalledPlugins { items })
}
#[tauri::command]
pub(crate) async fn plugin_installed(
    window: WebviewWindow,
    state: State<'_, crate::AppState>,
) -> Result<InstalledPlugins> {
    require_main(&window)?;
    let store = state.store.clone();
    tauri::async_runtime::spawn_blocking(move || installed(&store))
        .await
        .map_err(|_| STORAGE)?
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum Mutation {
    Enable,
    Disable,
    Remove,
    Rollback,
}
fn mutate(store: &Store, id: &str, operation: Mutation) -> Result<()> {
    let mut db = store.db()?;
    let tx = db
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(|_| STORAGE)?;
    let mut item = record(&tx, id)?.ok_or(UNAVAILABLE)?;
    let current = item.current.as_ref().ok_or(UNAVAILABLE)?;
    match operation {
        Mutation::Enable => {
            validate_manifest(&current.manifest)?;
            item.enabled = true;
        }
        Mutation::Disable => item.enabled = false,
        Mutation::Remove => {
            item.current = None;
            item.previous = None;
            item.enabled = false;
        }
        Mutation::Rollback => {
            let previous = item.previous.take().ok_or(UNAVAILABLE)?;
            validate_manifest(&previous.manifest)?;
            item.current = Some(previous);
        }
    }
    item.generation = uuid::Uuid::new_v4().to_string();
    save(&tx, id, &item)?;
    tag_projection::refresh(&tx, id)?;
    tx.commit().map_err(|_| STORAGE.into())
}
#[tauri::command]
pub(crate) async fn plugin_mutate(
    window: WebviewWindow,
    state: State<'_, crate::AppState>,
    id: String,
    operation: Mutation,
) -> Result<()> {
    require_main(&window)?;
    let store = state.store.clone();
    tauri::async_runtime::spawn_blocking(move || mutate(&store, &id, operation))
        .await
        .map_err(|_| STORAGE)?
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn store() -> (tempfile::TempDir, Store) {
        let directory = tempfile::tempdir().unwrap();
        let store = Store::new(directory.path().to_path_buf()).unwrap();
        (directory, store)
    }

    fn test_manifest(id: &str, version: &str) -> serde_json::Value {
        serde_json::json!({
            "schemaVersion": 1,
            "apiVersion": 1,
            "id": id,
            "name": { "en": "Example" },
            "description": { "en": "A test settings panel." },
            "version": version,
            "minAppVersion": "0.1.54",
            "permissions": [],
            "contributes": { "kind": "settingsPanel", "content": { "en": "Example text" } }
        })
    }

    fn zip_with(filename: &str, manifest: &serde_json::Value) -> Vec<u8> {
        let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
        let options = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated);
        zip.start_file(filename, options).unwrap();
        zip.write_all(&serde_json::to_vec(manifest).unwrap())
            .unwrap();
        zip.finish().unwrap().into_inner()
    }

    fn package(id: &str, version: &str, source: Source) -> Package {
        read_package(
            zip_with("plugin.json", &test_manifest(id, version)),
            source,
            None,
        )
        .unwrap()
    }

    fn github_source() -> Source {
        Source::Github {
            repo: "example/fixture".into(),
            repo_id: 10,
            owner_id: 20,
            release_id: 1,
            asset_id: 2,
        }
    }

    #[tokio::test]
    async fn update_hint_compares_release_and_installed_versions() {
        const ID: &str = "io.github.example.settings";
        let session = PluginSession::default();
        session.update_versions.lock().unwrap().insert(
            (10, 20),
            (
                Instant::now() + UPDATE_CHECK_TTL,
                version("1.10.0").unwrap(),
            ),
        );
        for (installed, source, expected) in [
            ("1.9.0", github_source(), Some("1.10.0")),
            ("1.10.0", github_source(), None),
            ("2.0.0", github_source(), None),
            ("1.9.0", Source::Local, None),
        ] {
            let current = package(ID, installed, source);
            assert_eq!(
                session.available_update(&current).await.unwrap().as_deref(),
                expected,
            );
        }
    }

    #[test]
    fn updates_preserve_disabled_state_and_stale_candidates_do_not_overwrite_it() {
        const ID: &str = "io.github.example.settings";
        let (_directory, store) = store();
        let session = PluginSession::default();
        let first = session
            .prepare(&store, package(ID, "1.0.0", Source::Local), None)
            .unwrap();
        assert!(!first.update);
        session.commit(&store, &first.token, true).unwrap();
        let second = session
            .prepare(&store, package(ID, "1.1.0", Source::Local), None)
            .unwrap();
        assert!(second.update);
        mutate(&store, ID, Mutation::Disable).unwrap();
        assert_eq!(
            session.commit(&store, &second.token, true).unwrap_err(),
            STALE
        );
        let second = session
            .prepare(&store, package(ID, "1.1.0", Source::Local), None)
            .unwrap();
        session.commit(&store, &second.token, true).unwrap();
        assert!(!record(&store.db().unwrap(), ID).unwrap().unwrap().enabled);
        mutate(&store, ID, Mutation::Rollback).unwrap();
        let item = record(&store.db().unwrap(), ID).unwrap().unwrap();
        assert_eq!(item.current.unwrap().manifest.version, "1.0.0");
        assert!(item.previous.is_none());
        assert!(!item.enabled);
    }

    #[test]
    fn packages_reject_unexpected_paths_versions_and_sources() {
        const ID: &str = "io.github.example.settings";
        let manifest = test_manifest(ID, "1.0.0");
        assert_eq!(repository("https://github.com/a/b/").unwrap(), "a/b");
        for invalid in [
            "https://example.test/a/b",
            "https://github.com/a/b/releases",
            "a/..",
            "a/b?x=1",
            "a/%2e%2e",
        ] {
            assert!(repository(invalid).is_err());
        }
        assert!(read_package(zip_with("../plugin.json", &manifest), Source::Local, None).is_err());
        assert!(read_package(
            zip_with("plugin.json", &manifest),
            Source::Local,
            Some("v2.0.0")
        )
        .is_err());
        let current = package(ID, "1.0.0", Source::Local);
        let mut altered = current.clone();
        altered.digest = "another".into();
        assert_eq!(
            check_update(&altered, &current).unwrap_err(),
            SOURCE_CHANGED
        );
        assert_eq!(
            check_update(&package(ID, "2.0.0", github_source()), &current).unwrap_err(),
            SOURCE_CHANGED
        );
    }

    #[test]
    fn empty_web_tags_remain_in_the_plugin_card_but_not_the_sidebar_or_local_tags() {
        use serde_json::json;
        const ID: &str = "io.github.example.tags";
        let (_directory, store) = store();
        let account = crate::tests::account();
        store.save_account(&account).unwrap();
        let mut raw = b"Message-ID: <tag-projection@example.test>\r\n".to_vec();
        raw.extend(crate::tests::raw());
        store
            .ingest(&account, "INBOX", "tag-projection", &raw, false)
            .unwrap();
        let mail = store
            .snapshot(&crate::tests::query())
            .unwrap()
            .messages
            .remove(0);
        let mut db = store.db().unwrap();
        db.execute(
            "INSERT INTO desktop_plugin_runtime(id,generation,enabled,contribution)
             VALUES(?1,'fixture',1,'webTagProvider')",
            [ID],
        )
        .unwrap();
        let output = serde_json::from_value(json!({
            "tags": [
                {
                    "name": "Used",
                    "remoteId": "used",
                    "color": "#2f6c57",
                    "groupName": "Project",
                    "groupPosition": 0,
                    "isSystem": false,
                    "isHidden": false,
                    "position": 0
                },
                {
                    "name": "Empty",
                    "remoteId": "empty",
                    "color": "#b86543",
                    "groupName": "Project",
                    "groupPosition": 0,
                    "isSystem": false,
                    "isHidden": false,
                    "position": 1
                }
            ],
            "messages": [{
                "messageId": mail.message_id,
                "subject": mail.subject,
                "sender": mail.sender,
                "date": mail.date,
                "size": mail.size,
                "tagIds": ["used"]
            }],
            "truncated": false
        }))
        .unwrap();
        let matched = tag_projection::match_output(&db, &account.id, output).unwrap();
        let tx = db.transaction().unwrap();
        let counts = tag_actions::publish_sync(&tx, ID, &account.id, matched).unwrap();
        let status_tags = tag_projection::tag_statuses(&tx, ID, &account.id).unwrap();
        tx.commit().unwrap();

        assert_eq!(counts.tag_count, 2);
        assert_eq!(counts.matched_tag_count, 1);
        assert_eq!(status_tags.len(), 2);
        assert_eq!(
            status_tags
                .iter()
                .find(|tag| tag.name == "Empty")
                .map(|tag| tag.matched_mail_count),
            Some(0)
        );
        let catalog = tag_projection::catalog(&db).unwrap();
        assert_eq!(catalog.len(), 1);
        assert_eq!(serde_json::to_value(&catalog[0]).unwrap()["name"], "Used");

        let tx = db.transaction().unwrap();
        tag_projection::set_local(&tx, ID, true).unwrap();
        tx.commit().unwrap();
        assert_eq!(store.mail(&mail.id).unwrap().tags, ["Used"]);
        assert_eq!(store.mail(&mail.id).unwrap().remote_tags, ["Used"]);
    }

    #[test]
    #[ignore = "set ANSER_TEST_PLUGIN_ZIP to the independently built provider package"]
    fn external_package_installs_runs_and_projects_matched_mail() {
        use serde_json::json;
        let path = std::env::var_os("ANSER_TEST_PLUGIN_ZIP").unwrap();
        let package = read_package(std::fs::read(path).unwrap(), Source::Local, None).unwrap();
        let id = package.manifest.id.clone();
        let (_directory, store) = store();
        let session = PluginSession::default();
        let prepared = session.prepare(&store, package, None).unwrap();
        assert!(
            prepared.package.module.is_empty(),
            "desktop UI only receives metadata"
        );
        session.commit(&store, &prepared.token, true).unwrap();
        let mut account = crate::tests::account();
        account.provider = "netease".into();
        store.save_account(&account).unwrap();
        let mut raw = b"Message-ID: <plugin-fixture@example.test>\r\n".to_vec();
        raw.extend(crate::tests::raw());
        store
            .ingest(&account, "INBOX", "plugin-fixture", &raw, false)
            .unwrap();
        let mail = store
            .snapshot(&crate::tests::query())
            .unwrap()
            .messages
            .remove(0);
        let mut another = account.clone();
        another.id = "foreign-account".into();
        another.email = "another@example.test".into();
        store.save_account(&another).unwrap();
        store
            .ingest(&another, "INBOX", "plugin-fixture", &raw, false)
            .unwrap();

        let backend = record(&store.db().unwrap(), &id)
            .unwrap()
            .unwrap()
            .current
            .unwrap();
        let Contribution::WebTagProvider { configuration } = backend.manifest.contributes else {
            panic!("web tag provider required")
        };
        let bytes = BASE64.decode(&backend.module).unwrap();
        let result = wasm::run(&bytes, &json!({"action":"syncTags","sessionPath":"/js6/"}),
            &mut |request, _| {
                let method = request["method"].as_str().unwrap();
                let path = request["path"].as_str().unwrap();
                let query: BTreeMap<String, String> = serde_json::from_value(request["query"].clone()).unwrap();
                assert!(configuration.allows_request(method, path, &query));
                let body = if query["func"] == "mbox:listTags" {
                    json!({"code":"S_OK","var":[["project",{"alias":"Project"}]]})
                } else {
                    json!({"code":"S_OK","var":[{"id":"fixture","subject":mail.subject,"messageId":mail.message_id,"tag":["project"]}]})
                };
                Ok(json!({"status":200,"contentType":"application/json","body":body.to_string()}))
            }).unwrap();
        let output = serde_json::from_value(result["ok"].clone()).unwrap();
        let mut db = store.db().unwrap();
        let matched = tag_projection::match_output(&db, &account.id, output).unwrap();
        let tx = db.transaction().unwrap();
        let counts = tag_actions::publish_sync(&tx, &id, &account.id, matched).unwrap();
        tx.commit().unwrap();
        assert_eq!(counts.matched_mail_count, 1);
        assert_eq!(store.mail(&mail.id).unwrap().remote_tags, ["Project"]);
        assert!(store
            .snapshot(&crate::tests::query())
            .unwrap()
            .messages
            .iter()
            .filter(|message| message.account_id == another.id)
            .all(|message| message.remote_tags.is_empty()));
        let tx = db.transaction().unwrap();
        tag_projection::set_local(&tx, &id, true).unwrap();
        tx.commit().unwrap();
        assert_eq!(store.mail(&mail.id).unwrap().tags, ["Project"]);
        let tx = db.transaction().unwrap();
        tag_projection::set_local(&tx, &id, false).unwrap();
        tx.commit().unwrap();
        assert!(store.mail(&mail.id).unwrap().tags.is_empty());
        assert_eq!(
            archive::digest(&store.message_raw(&store.mail(&mail.id).unwrap()).unwrap()),
            archive::digest(&raw)
        );
        mutate(&store, &id, Mutation::Disable).unwrap();
        assert!(store.mail(&mail.id).unwrap().remote_tags.is_empty());
        mutate(&store, &id, Mutation::Enable).unwrap();
        assert_eq!(store.mail(&mail.id).unwrap().remote_tags, ["Project"]);
        mutate(&store, &id, Mutation::Remove).unwrap();
        assert!(store.mail(&mail.id).unwrap().remote_tags.is_empty());
    }

    #[tokio::test]
    #[ignore = "requires anonymous access to the published GitHub release"]
    async fn public_netease_release_installs_without_an_account() {
        let package = download("ansermail/anser-plugin-netease-tags", None)
            .await
            .unwrap();
        assert_eq!(package.manifest.id, "io.github.ansermail.netease-tags");
        assert!(matches!(
            package.manifest.contributes,
            Contribution::WebTagProvider { .. }
        ));
        let (_directory, store) = store();
        let session = PluginSession::default();
        let id = package.manifest.id.clone();
        assert_eq!(session.available_update(&package).await.unwrap(), None);
        let mut older = package.clone();
        older.manifest.version = "0.0.0".into();
        assert_eq!(
            session.available_update(&older).await.unwrap().as_deref(),
            Some(package.manifest.version.as_str()),
        );
        let prepared = session.prepare(&store, package, None).unwrap();
        session.commit(&store, &prepared.token, true).unwrap();
        assert!(record(&store.db().unwrap(), &id).unwrap().unwrap().enabled);
    }
}
