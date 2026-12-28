//! The live site: it notices what changed on the disk, and finds the page of an address.

use crate::{
    Failure, activity, api,
    archive::Archive,
    dictionary,
    equipment::{self, Catalog},
    git::{Commit, Git},
    html::{Html, html, url_part},
    http::{Keep, Request, Response, Status},
    index::Kind,
    items,
    library::{Library, Listing, Stamp},
    map_index::{MapData, Stamp as MapStamp},
    map_page,
    page::{Page, heading},
    pictures::Pictures,
    progress, records, search, stability,
};
use std::{
    collections::HashSet,
    path::PathBuf,
    sync::{Arc, Mutex, PoisonError},
};

/// Answers requests from the repository as it is at that moment.
#[derive(Debug)]
pub(crate) struct Site {
    git: Git,
    live: Mutex<Live>,
    items: Mutex<ItemsLive>,
    map: Mutex<MapLive>,
}

/// The equipment catalogue, and the stamps that say when to reread it.
#[derive(Debug)]
struct ItemsLive {
    root: PathBuf,
    stamps: (Option<Stamp>, Option<Stamp>),
    catalog: Arc<Catalog>,
}

impl ItemsLive {
    fn open(root: PathBuf) -> Self {
        let stamps = equipment::stamps(&root);
        let catalog = Arc::new(Catalog::load(&root));
        Self {
            root,
            stamps,
            catalog,
        }
    }

    fn refresh(&mut self) {
        let stamps = equipment::stamps(&self.root);
        if stamps != self.stamps {
            self.catalog = Arc::new(Catalog::load(&self.root));
            self.stamps = stamps;
        }
    }
}

/// The client map, and the stamps that say when to read it again. The function sweep is
/// 126 MB on disk; `MapData::load` only runs again when one of its three sources changes.
#[derive(Debug)]
struct MapLive {
    root: PathBuf,
    stamps: (Option<MapStamp>, (MapStamp, MapStamp)),
    data: Arc<MapData>,
}

impl MapLive {
    fn open(root: PathBuf) -> Self {
        let stamps = MapData::stamps(&root);
        let data = Arc::new(MapData::load(&root).unwrap_or_default());
        Self { root, stamps, data }
    }

    fn refresh(&mut self) -> Result<(), Failure> {
        let stamps = MapData::stamps(&self.root);
        if stamps != self.stamps {
            self.data = Arc::new(MapData::load(&self.root)?);
            self.stamps = stamps;
        }
        Ok(())
    }
}

/// What was read, and how to tell that it is old.
#[derive(Debug)]
struct Live {
    root: PathBuf,
    library: Library,
    pictures: Pictures,
    git_state: Vec<Option<Stamp>>,
    listing: Listing,
    /// Every file that git does not ignore.
    repository: HashSet<String>,
    commits: Vec<Commit>,
    archive: Arc<Archive>,
}

impl Live {
    fn refresh(&mut self, git: &Git) -> Result<(), Failure> {
        let git_state = git.state();
        let listing = self.library.list()?;
        let git_moved = git_state != self.git_state;
        let mut changed = false;
        if git_moved {
            let commits = git.commits()?;
            changed |= commits != self.commits;
            self.commits = commits;
        }
        if git_moved || listing.needs_git(&self.listing) {
            let repository = git.not_ignored()?;
            changed |= repository != self.repository;
            self.repository = repository;
        }
        changed |= self.library.update(&listing, &self.repository);
        let pictures = Pictures::load(&self.root);
        changed |= pictures != self.pictures;
        self.pictures = pictures;
        if changed {
            let commits = self.commits.clone();
            self.archive = Arc::new(Archive::build(
                &self.library,
                commits,
                &self.repository,
                self.pictures.clone(),
            ));
        }
        self.git_state = git_state;
        self.listing = listing;
        Ok(())
    }
}

impl Site {
    /// Reads the whole repository once.
    pub(crate) fn open(root: PathBuf) -> Result<Self, Failure> {
        let git = Git::open(root.clone())?;
        let items = Mutex::new(ItemsLive::open(root.clone()));
        let map = Mutex::new(MapLive::open(root.clone()));
        let mut live = Live {
            root: root.clone(),
            library: Library::new(root),
            pictures: Pictures::default(),
            git_state: Vec::new(),
            listing: Listing::default(),
            repository: HashSet::new(),
            commits: Vec::new(),
            archive: Arc::default(),
        };
        live.refresh(&git)?;
        Ok(Self {
            git,
            live: Mutex::new(live),
            items,
            map,
        })
    }

    /// The equipment catalogue of this moment. A page keeps the one it started with.
    fn catalog(&self) -> Arc<Catalog> {
        let mut items = self.items.lock().unwrap_or_else(PoisonError::into_inner);
        items.refresh();
        Arc::clone(&items.catalog)
    }

    /// The client map of this moment. A page keeps the one it started with.
    fn map(&self) -> Result<Arc<MapData>, Failure> {
        let mut map = self.map.lock().unwrap_or_else(PoisonError::into_inner);
        map.refresh()?;
        Ok(Arc::clone(&map.data))
    }

    /// The archive of this moment. A page keeps the one it started with.
    pub(crate) fn archive(&self) -> Result<Arc<Archive>, Failure> {
        let mut live = self.live.lock().unwrap_or_else(PoisonError::into_inner);
        live.refresh(&self.git)?;
        Ok(Arc::clone(&live.archive))
    }

    pub(crate) fn answer(&self, request: &Request) -> Response {
        let path: Vec<&str> = request.path.iter().map(String::as_str).collect();
        if let Some(file) = file(&path) {
            return file;
        }
        if let Some(response) = self.item_icon(&path) {
            return response;
        }
        if let Some(response) = self.picture(&path) {
            return response;
        }
        if let Some(response) = self.map_endpoint(&path, request) {
            return response;
        }
        if api::is_endpoint(&path) {
            return self.endpoint(&path, request);
        }
        if items::is_endpoint(&path) {
            return Response::json(Status::Ok, &items::data(&self.catalog(), request));
        }
        if path == ["systems"] {
            return Response::moved("/#systems");
        }
        let page = self
            .archive()
            .and_then(|archive| self.page(&archive, &path, request));
        let (status, page) = match page {
            Ok(Some(page)) => (Status::Ok, page),
            Ok(None) => (Status::NotFound, not_found(&path)),
            Err(failure) => (Status::Failed, failed(&failure)),
        };
        Response::page(status, page.document(request.value("q")))
    }

    /// The bytes of one item's icon, for a `/items/icon/<name>` address. `None` lets the
    /// request fall through to the rest of the routing (which finds nothing and answers 404),
    /// except when the path really is this shape, where a missing icon is its own 404.
    fn item_icon(&self, path: &[&str]) -> Option<Response> {
        let ["items", "icon", name] = path else {
            return None;
        };
        Some(
            items::icon_response(&self.catalog(), name)
                .unwrap_or_else(|| Response::text(Status::NotFound, "No such icon.")),
        )
    }

    /// The bytes of one kept picture, for a `/history/<id>/<file>` address.
    fn picture(&self, path: &[&str]) -> Option<Response> {
        let ["history", id, file] = path else {
            return None;
        };
        let response = self
            .archive()
            .ok()
            .and_then(|archive| archive.pictures.response(id, file));
        Some(response.unwrap_or_else(|| Response::text(Status::NotFound, "No such picture.")))
    }

    /// The map's binary and JSON endpoints, read from `.azoth/client-map/` and
    /// `research/atlas/map/`. `None` lets the request fall through for a path that is not
    /// one of these.
    fn map_endpoint(&self, path: &[&str], request: &Request) -> Option<Response> {
        if !matches!(path, ["api", "map", _]) {
            return None;
        }
        let data = match self.map() {
            Ok(data) => data,
            Err(failure) => return Some(api::failure_json(&failure.to_string())),
        };
        Some(match path[2] {
            "functions.bin" => {
                let wire = data
                    .functions
                    .as_ref()
                    .map_or_else(Vec::new, |found| found.wire.clone());
                Response::owned_file("application/octet-stream", Keep::Week, wire)
            }
            "meta.json" => Response::json(Status::Ok, &map_page::meta(&data)),
            "entries.json" => Response::json(Status::Ok, &map_page::entries_list(&data.entries)),
            "function.json" => {
                let text = request.value("va");
                let Some(va) = crate::names::address(text) else {
                    return Some(Response::json(
                        Status::BadRequest,
                        &serde_json::json!({ "error": "missing or bad ?va=" }),
                    ));
                };
                let Some(functions) = &data.functions else {
                    return Some(Response::text(
                        Status::NotFound,
                        "No function sweep on this computer.",
                    ));
                };
                match map_page::function_detail(functions, va) {
                    Some(detail) => Response::json(Status::Ok, &detail),
                    None => Response::text(Status::NotFound, "Not a sweep candidate."),
                }
            }
            "entry.json" => {
                let id = request.value("id");
                if id.is_empty() {
                    return Some(Response::json(
                        Status::BadRequest,
                        &serde_json::json!({ "error": "missing ?id=" }),
                    ));
                }
                match map_page::entry_detail(&data.entries, id) {
                    Some(detail) => Response::json(Status::Ok, &detail),
                    None => Response::text(Status::NotFound, "No such entry."),
                }
            }
            _ => return None,
        })
    }

    /// The JSON endpoints and the plain-text outline, read from the archive of this moment.
    fn endpoint(&self, path: &[&str], request: &Request) -> Response {
        if path == ["api", "search.json"] && request.value("q").is_empty() {
            return api::missing_query();
        }
        match self.archive() {
            Ok(archive) => api::answer(&archive, &self.catalog(), path, request)
                .unwrap_or_else(|| Response::text(Status::NotFound, "Unknown endpoint.")),
            Err(_) if path == ["llms.txt"] => api::failure_text(),
            Err(failure) => api::failure_json(&failure.to_string()),
        }
    }

    fn page(
        &self,
        archive: &Archive,
        path: &[&str],
        request: &Request,
    ) -> Result<Option<Page>, Failure> {
        Ok(match path {
            [] => Some(progress::page(archive)),
            ["map"] => {
                let data = self.map()?;
                Some(map_page::page(&data))
            }
            ["stability"] => Some(stability::page(archive)),
            ["activity"] => activity::page(archive, None),
            ["activity", month] => activity::page(archive, Some(month)),
            ["dictionary"] => Some(dictionary::overview(archive)),
            ["items"] => Some(items::list(&self.catalog(), request)),
            ["records"] => Some(records::overview(archive)),
            ["problems"] => Some(records::problems(archive)),
            ["search"] => Some(search::page(archive, &self.catalog(), request)),
            [folder] => Kind::of_folder(folder).map(|kind| records::list(archive, kind, request)),
            ["items", id] => items::detail(&self.catalog(), id),
            ["systems", id] => records::system(archive, id),
            ["findings", name] => records::finding(archive, name),
            ["runs", name] => records::run(archive, name),
            ["pending", name] => records::pending(archive, name),
            ["decisions", number] => records::decision(archive, number),
            ["documents", path @ ..] => records::document(archive, &path.join("/")),
            ["cards", uid] => dictionary::card(archive, uid),
            ["wires", id] => dictionary::wire(archive, id),
            ["components", name] => dictionary::component(archive, name),
            ["functions", place] => dictionary::function(archive, place),
            ["types", name] => dictionary::registered_type(archive, name),
            ["commits", hash] => self.commit(archive, hash)?,
            _ => None,
        })
    }

    /// The hash is looked up in the history first, so only a real one reaches git.
    fn commit(&self, archive: &Archive, hash: &str) -> Result<Option<Page>, Failure> {
        let mut commits = archive.commits.iter();
        let Some(commit) = commits.find(|commit| commit.short() == hash || commit.hash == hash)
        else {
            return Ok(None);
        };
        let changes = self.git.changes(commit)?;
        Ok(Some(activity::commit(archive, commit, &changes)))
    }
}

/// The files that come with the program. The design ones are the repository's own.
fn file(path: &[&str]) -> Option<Response> {
    let (kind, keep, body): (&'static str, Keep, &'static [u8]) = match path {
        ["site.css"] => (
            "text/css; charset=utf-8",
            Keep::Never,
            include_bytes!("../assets/site.css"),
        ),
        ["site.js"] => (
            "text/javascript; charset=utf-8",
            Keep::Never,
            include_bytes!("../assets/site.js"),
        ),
        ["icon.svg"] => (
            "image/svg+xml",
            Keep::Never,
            include_bytes!("../assets/icon.svg"),
        ),
        ["map.css"] => (
            "text/css; charset=utf-8",
            Keep::Never,
            include_bytes!("../assets/map.css"),
        ),
        ["map.js"] => (
            "text/javascript; charset=utf-8",
            Keep::Never,
            include_bytes!("../assets/map.js"),
        ),
        ["design", "controls.css"] => (
            "text/css; charset=utf-8",
            Keep::Never,
            include_bytes!("../../../docs/design/controls.css"),
        ),
        ["design", "assets", "patina.jpg"] => (
            "image/jpeg",
            Keep::Week,
            include_bytes!("../../../docs/design/assets/patina.jpg"),
        ),
        ["fonts", "newsreader.ttf"] => (
            "font/ttf",
            Keep::Week,
            include_bytes!("../../client-manager/assets/fonts/Newsreader-VF.ttf"),
        ),
        ["fonts", "inter.ttf"] => (
            "font/ttf",
            Keep::Week,
            include_bytes!("../../client-manager/assets/fonts/Inter-VF.ttf"),
        ),
        _ => return None,
    };
    Some(Response::file(kind, keep, body))
}

fn not_found(path: &[&str]) -> Page {
    let last = path.last().copied().unwrap_or_default();
    let search = if last.is_empty() {
        Html::default()
    } else {
        html!(
            "<p><a href=\"/search?q={}\">Search for “{}”</a></p>",
            url_part(last),
            last
        )
    };
    Page {
        title: "Nothing here".to_owned(),
        section: None,
        body: html!(
            "{}<p class=\"lead\">No record, name or document has this address. It may have been \
             renamed, or it may be a file that this site does not show.</p>{}",
            heading(&[], &html!("Nothing here")),
            search
        ),
    }
}

fn failed(failure: &Failure) -> Page {
    Page {
        title: "Cannot read the repository".to_owned(),
        section: None,
        body: html!(
            "{}<p class=\"lead\">{}</p><p>Reload the page to try again.</p>",
            heading(&[], &html!("Cannot read the repository")),
            failure.to_string()
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        collections::{BTreeMap, BTreeSet},
        fs,
        io::Write,
        path::Path,
        process::{Command, Stdio},
        sync::OnceLock,
    };

    /// The real repository: these tests are about what the site would show of it.
    fn site() -> &'static Site {
        static SITE: OnceLock<Site> = OnceLock::new();
        SITE.get_or_init(|| {
            Site::open(Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")).unwrap()
        })
    }

    fn get(target: &str) -> (Status, String) {
        let response = site().answer(&Request::parse(target).unwrap());
        let body = String::from_utf8_lossy(&response.body).into_owned();
        (response.status, body)
    }

    fn json_at(target: &str) -> serde_json::Value {
        let (status, body) = get(target);
        assert_eq!(status, Status::Ok, "{target}");
        serde_json::from_str(&body).unwrap()
    }

    /// The markup of one page, without looking at the disk again.
    fn open(archive: &Archive, target: &str) -> Option<String> {
        let request = Request::parse(target).unwrap();
        let path: Vec<&str> = request.path.iter().map(String::as_str).collect();
        let page = site().page(archive, &path, &request).unwrap()?;
        Some(page.body.as_str().to_owned())
    }

    /// The addresses inside the site that a page links to, without their anchors.
    fn targets(page: &str) -> BTreeSet<String> {
        page.split("href=\"/")
            .skip(1)
            .filter_map(|rest| rest.split(['"', '#']).next())
            .map(|target| format!("/{}", target.replace("&amp;", "&")))
            .collect()
    }

    #[test]
    fn a_path_out_of_the_site_finds_nothing() {
        for target in [
            "/../../.env",
            "/..%2f..%2f.env",
            "/documents/../.env",
            "/documents/..%2F..%2F.env",
            "/documents/docs/../.env",
            "/documents/docs/..%5C..%5C.env",
            "/documents/%2Fetc%2Fpasswd",
            "/documents/C:%5CWindows%5Cwin.ini",
            "/documents/.env",
            "/documents/services/.env",
            "/documents/.azoth/private-install.json",
            "/documents/research/atlas/observed-endpoints.json",
            "/documents/research/sessions/README.md",
            "/documents/research/progress/history.jsonl",
            "/documents/platform/intranet/src/main.rs",
            "/documents",
            "/documents/",
            "/design/../../../.env",
            "/design/assets/..%2F..%2F..%2F.env",
            "/findings/..%2F..%2Fresearch%2Fsessions",
            "/commits/--output=x",
            "/commits/HEAD",
        ] {
            let (status, body) = get(target);
            let is_list = target.trim_end_matches('/') == "/documents";
            assert_eq!(status == Status::Ok, is_list, "{target}");
            assert!(!body.contains("BEGIN"), "{target}");
        }
    }

    #[test]
    fn private_files_are_in_no_page_and_no_search() {
        let archive = site().archive().unwrap();
        for path in archive.documents.keys() {
            assert!(!crate::library::is_private(path), "{path}");
        }
        for entry in &archive.index.entries {
            assert!(!entry.url.contains("sessions/"), "{}", entry.url);
            assert!(!entry.url.contains("observed-endpoints"), "{}", entry.url);
        }
    }

    #[test]
    fn git_ignores_none_of_the_files_it_shows() {
        let archive = site().archive().unwrap();
        let paths: Vec<_> = archive.documents.keys().cloned().collect();
        let mut git = Command::new("git")
            .args(["-C", env!("CARGO_MANIFEST_DIR"), "-C", "../.."])
            .args(["check-ignore", "--stdin"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let mut input = git.stdin.take().unwrap();
        input.write_all(paths.join("\n").as_bytes()).unwrap();
        drop(input);
        let ignored = git.wait_with_output().unwrap().stdout;
        assert_eq!(String::from_utf8_lossy(&ignored), "");
    }

    /// A small repository that goes away with the test.
    struct Scratch(PathBuf);

    impl Scratch {
        fn new() -> Self {
            let name = format!("everfall-intranet-{}", std::process::id());
            let scratch = Self(std::env::temp_dir().join(name));
            fs::create_dir_all(&scratch.0).unwrap();
            scratch.git(&["init", "--quiet"]);
            scratch
        }

        fn write(&self, path: &str, text: &str) {
            let path = self.0.join(path);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, text).unwrap();
        }

        fn finding(&self, name: &str, title: &str) {
            let text = format!(
                "---\nid: finding-{name}\ndate: 2026-01-02\ntitle: {title}\nstatus: current\n\
                 evidence: [live]\nbuilds: []\nwires: []\nfunctions: []\ncards: []\nruns: []\n\
                 ---\n\nWords.\n"
            );
            self.write(&format!("research/findings/{name}.md"), &text);
        }

        fn git(&self, arguments: &[&str]) {
            let done = Command::new("git")
                .current_dir(&self.0)
                .args([
                    "-c",
                    "user.name=Test",
                    "-c",
                    "user.email=test@example.invalid",
                ])
                .args(["-c", "commit.gpgsign=false"])
                .args(arguments)
                .output()
                .unwrap();
            assert!(done.status.success(), "{arguments:?}: {done:?}");
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            fs::remove_dir_all(&self.0).ok();
        }
    }

    #[test]
    fn a_change_on_the_disk_shows_on_the_next_load_and_an_ignored_file_never() {
        let scratch = Scratch::new();
        scratch.write(".gitignore", "secret.md\n");
        scratch.write(".env", "TOKEN=hidden-value\n");
        scratch.write("research/sessions/x.md", "# hidden-value\n");
        scratch.finding("a", "Before");
        scratch.finding("secret", "hidden-value");
        scratch.git(&["add", "research/findings/a.md"]);
        scratch.git(&["commit", "--quiet", "--message", "docs: the first finding"]);
        let site = Site::open(scratch.0.clone()).unwrap();
        let get = |target: &str| {
            let response = site.answer(&Request::parse(target).unwrap());
            (
                response.status,
                String::from_utf8_lossy(&response.body).into_owned(),
            )
        };
        assert!(get("/findings/a").1.contains("<h1>Before</h1>"));

        scratch.finding("a", "After the edit");
        assert!(get("/findings/a").1.contains("<h1>After the edit</h1>"));

        scratch.finding("b", "A new one");
        assert!(get("/findings").1.contains("A new one"));
        assert!(get("/search?q=new").1.contains("/findings/b"));

        scratch.git(&["add", "research/findings/b.md"]);
        scratch.git(&["commit", "--quiet", "--message", "docs: the second finding"]);
        assert!(get("/activity").1.contains("the second finding"));

        fs::remove_file(scratch.0.join("research/findings/b.md")).unwrap();
        assert_eq!(get("/findings/b").0, Status::NotFound);

        scratch.finding("broken", "x\nstatus: current");
        assert!(get("/problems").1.contains("status appears twice"));
        assert_eq!(get("/findings/broken").0, Status::NotFound);

        assert_eq!(get("/findings/secret").0, Status::NotFound);
        for target in [
            "/findings",
            "/documents",
            "/problems",
            "/search?q=TOKEN",
            "/stability",
            "/api/progress.json",
            "/api/stability.json",
            "/api/search.json?q=TOKEN",
            "/llms.txt",
        ] {
            assert!(!get(target).1.contains("hidden-value"), "{target}");
        }
        assert!(
            get("/search?q=hidden-value")
                .1
                .contains("Nothing is written")
        );
        let hidden: serde_json::Value =
            serde_json::from_str(&get("/api/search.json?q=hidden-value").1).unwrap();
        assert_eq!(hidden["total"], 0);
        assert!(hidden["groups"].as_array().unwrap().is_empty());
        let (status, body) = get("/api/search.json");
        assert_eq!(status, Status::BadRequest);
        assert!(body.contains("missing q parameter"));
        let stability: serde_json::Value =
            serde_json::from_str(&get("/api/stability.json").1).unwrap();
        assert_eq!(stability["summary"]["runs"], 0);
        assert!(stability["summary"]["unconfirmed_percent"].is_null());
        assert!(stability["buckets"].as_array().unwrap().is_empty());
    }

    #[test]
    fn a_note_picture_is_shown_and_only_listed_history_files_are_served() {
        let dir =
            std::env::temp_dir().join(format!("everfall-intranet-pictures-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let write = |path: &str, bytes: &[u8]| {
            let path = dir.join(path);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, bytes).unwrap();
        };
        write(
            "research/findings/a.md",
            b"---\nid: finding-a\ndate: 2026-01-02\ntitle: With picture\nstatus: current\n\
              evidence: [live]\nbuilds: []\nwires: []\nfunctions: []\ncards: []\nruns: []\n\
              ---\n\n![the door opens](history:run-a/pic.webp)\n\n![gone](history:run-b/pic.webp)\n",
        );
        write(".azoth/history/run-a/pic.webp", b"webp-bytes");
        write(".azoth/history/run-a/unlisted.webp", b"hidden");
        write(
            ".azoth/history/run-a/pictures.jsonl",
            b"{\"file\":\"pic.webp\"}\n",
        );
        let git = |arguments: &[&str]| {
            let done = Command::new("git")
                .current_dir(&dir)
                .args([
                    "-c",
                    "user.name=Test",
                    "-c",
                    "user.email=test@example.invalid",
                    "-c",
                    "commit.gpgsign=false",
                ])
                .args(arguments)
                .output()
                .unwrap();
            assert!(done.status.success(), "{arguments:?}: {done:?}");
        };
        git(&["init", "--quiet"]);
        git(&["add", "research/findings/a.md"]);
        git(&[
            "commit",
            "--quiet",
            "--message",
            "docs: a finding with a picture",
        ]);
        let site = Site::open(dir.clone()).unwrap();
        let get = |target: &str| {
            let response = site.answer(&Request::parse(target).unwrap());
            (response.status, response.body.to_vec())
        };
        let page = String::from_utf8_lossy(&get("/findings/a").1).into_owned();
        assert!(
            page.contains("<img src=\"/history/run-a/pic.webp\""),
            "{page}"
        );
        assert!(page.contains("loading=\"lazy\""), "{page}");
        assert!(page.contains("the door opens"), "{page}");
        assert!(page.contains("picture not on this computer"), "{page}");
        let (status, body) = get("/history/run-a/pic.webp");
        assert_eq!(status, Status::Ok);
        assert_eq!(body, b"webp-bytes");
        for target in [
            "/history/run-a/unlisted.webp",
            "/history/run-a/../pic.webp",
            "/history/..%2Frun-a/pic.webp",
            "/history/run-a/pic.png",
            "/history/missing/pic.webp",
            "/history/run-a/pic.webp/extra",
        ] {
            assert_eq!(get(target).0, Status::NotFound, "{target}");
        }
        let (status, body) = get("/history/..%2Frun-a/pic.webp");
        assert_eq!(status, Status::NotFound);
        assert!(!String::from_utf8_lossy(&body).contains("webp-bytes"));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn every_page_opens_and_every_link_leads_to_one() {
        let archive = site().archive().unwrap();
        let main = [
            "/",
            "/stability",
            "/activity",
            "/activity/2026-10",
            "/dictionary",
            "/records",
            "/problems",
            "/search",
            "/search?q=0x8a",
            "/search?q=FUN_146e65660",
            "/search?q=equip+item",
            "/search?q=the&kind=documents",
            "/api/progress.json",
            "/api/stability.json",
            "/api/search.json?q=0x8a",
            "/api/search.json?q=equip+item&kind=cards",
            "/llms.txt",
        ];
        let lists = Kind::ALL
            .iter()
            .filter(|kind| **kind != Kind::System)
            .map(|kind| format!("/{}", kind.folder()));
        let entries = archive.index.entries.iter();
        let entries = entries.map(|entry| entry.url.split('#').next().unwrap().to_owned());
        let mut waiting: BTreeSet<String> = main.iter().map(|url| (*url).to_owned()).collect();
        waiting.extend(lists.chain(entries));
        let mut seen = BTreeSet::new();
        let mut commits = 3;
        while let Some(target) = waiting.pop_first() {
            seen.insert(target.clone());
            if target.starts_with("/api/") || target == "/llms.txt" {
                let (status, body) = get(&target);
                assert_eq!(status, Status::Ok, "{target}");
                assert!(!body.is_empty(), "{target}");
                continue;
            }
            if target.starts_with("/commits/") && archive.index.at_url(&target).is_some() {
                // Each of these pages asks git, and they are all alike.
                if commits == 0 {
                    continue;
                }
                commits -= 1;
            }
            let page = open(&archive, &target);
            assert!(page.is_some(), "{target} does not open");
            waiting.extend(targets(&page.unwrap()).difference(&seen).cloned());
        }
        assert!(seen.len() > archive.index.of_kind(Kind::Wire).count());
    }

    #[test]
    fn an_address_with_an_anchor_finds_it_on_its_page() {
        let archive = site().archive().unwrap();
        let mut pages: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
        for entry in &archive.index.entries {
            if let Some((page, anchor)) = entry.url.split_once('#') {
                pages.entry(page).or_default().push(anchor);
            }
        }
        assert!(!pages.is_empty());
        for (page, anchors) in pages {
            let markup = open(&archive, page).unwrap();
            for anchor in anchors {
                assert!(
                    markup.contains(&format!("id=\"{anchor}\"")),
                    "{page}#{anchor}"
                );
            }
        }
    }

    #[test]
    fn findings_and_runs_are_listed_newest_first() {
        let archive = site().archive().unwrap();
        let findings = archive.findings.values().map(|text| &text.record);
        let findings = findings.map(|finding| (&finding.id, &finding.date));
        let runs = archive.runs.values().map(|text| &text.record);
        let runs = runs.map(|run| (&run.id, &run.date));
        let date_of: BTreeMap<_, _> = findings.chain(runs).collect();
        for kind in [Kind::Finding, Kind::Run] {
            let dates: Vec<_> = archive
                .index
                .of_kind(kind)
                .map(|entry| date_of[&entry.key])
                .collect();
            assert!(dates.is_sorted_by(|a, b| a >= b), "{kind:?}: {dates:?}");
        }
    }

    #[test]
    fn a_corrected_or_superseded_finding_says_so_before_its_text() {
        let archive = site().archive().unwrap();
        let mut seen = 0;
        for (name, text) in &archive.findings {
            let word = text.record.status.state().label;
            if word == "Current" {
                continue;
            }
            seen += 1;
            let (_, body) = get(&Kind::Finding.url(name));
            let warning = body.find("class=\"warning\"").unwrap();
            assert!(warning < body.find("class=\"detail\"").unwrap(), "{name}");
            assert!(body[warning..].contains(word), "{name}");
        }
        assert!(seen > 0);
    }

    #[test]
    fn the_json_endpoints_carry_the_same_numbers_as_the_pages() {
        let archive = site().archive().unwrap();
        let now = archive.now();
        let progress = json_at("/api/progress.json");
        for (field, expected) in [
            ("findings", now.findings),
            ("runs", now.runs),
            ("capabilities", now.capabilities),
            ("systems", now.systems),
            ("cards", now.cards),
        ] {
            assert_eq!(
                progress["totals"][field].as_u64().unwrap() as usize,
                expected,
                "{field}"
            );
        }
        let understood = now.knowledge.get(crate::record::Knowledge::Understood);
        let served = now.server.get(crate::record::Server::Verified);
        assert_eq!(
            progress["totals"]["knowledge"]["understood"]
                .as_u64()
                .unwrap() as usize,
            understood
        );
        assert_eq!(
            progress["totals"]["server"]["verified"].as_u64().unwrap() as usize,
            served
        );
        assert_eq!(
            progress["measures"]["understood"]["percent"],
            crate::archive::percent(understood, now.capabilities)
        );
        assert_eq!(
            progress["measures"]["served"]["percent"],
            crate::archive::percent(served, now.capabilities)
        );
        assert_eq!(
            progress["totals"]["pending"]["open"].as_u64().unwrap() as usize,
            archive.pending_in(crate::record::PendingState::Open)
        );
        assert_eq!(
            progress["totals"]["pending"]["blocked"].as_u64().unwrap() as usize,
            archive.pending_in(crate::record::PendingState::Blocked)
        );
        assert_eq!(progress["totals"]["pending"]["unfinished"], now.pending);
        assert_eq!(
            progress["history"].as_array().unwrap().len(),
            archive.history.len()
        );
        assert_eq!(
            progress["systems"].as_array().unwrap().len(),
            archive.systems.len()
        );
        assert!(progress["goal_now"].is_string());
        assert!(progress["next_step"].is_string());

        let stability = json_at("/api/stability.json");
        let summary = &stability["summary"];
        assert_eq!(
            summary["runs"].as_u64().unwrap() as usize,
            archive.runs.len()
        );
        let buckets = stability["buckets"].as_array().unwrap();
        let bucket_runs: u64 = buckets
            .iter()
            .map(|bucket| bucket["runs"].as_u64().unwrap_or(0))
            .sum();
        assert_eq!(bucket_runs as usize, archive.runs.len());
        let last = stability["cumulative"].as_array().unwrap().last().unwrap();
        assert_eq!(last["runs"].as_u64().unwrap() as usize, archive.runs.len());
        assert_eq!(
            summary["open_blockers"].as_u64().unwrap() as usize,
            archive.pending_in(crate::record::PendingState::Blocked)
        );
        assert_eq!(
            stability["decisions"].as_array().unwrap().len(),
            archive.decisions.len()
        );
        for finding in stability["crash_findings"].as_array().unwrap() {
            let title = finding["title"].as_str().unwrap().to_ascii_lowercase();
            assert!(title.contains("crash"), "{title}");
            assert!(finding["url"].as_str().unwrap().starts_with("/findings/"));
        }
        for run in stability["runs_not_confirmed"].as_array().unwrap() {
            assert_ne!(run["result"].as_str(), Some("confirmed"));
            assert!(run["url"].as_str().unwrap().starts_with("/runs/"));
        }
        assert_eq!(
            stability["server_history"].as_array().unwrap().len(),
            archive.server_history.len()
        );
        assert_eq!(
            stability["server_summary"]["days"].as_u64().unwrap() as usize,
            archive.server_history.len()
        );
        let (status, page) = get("/stability");
        assert_eq!(status, Status::Ok);
        assert!(page.contains("How this is counted"));
        assert!(page.contains("Server health over time"));
        assert!(page.contains("/api/stability.json"));
    }

    #[test]
    fn the_search_json_and_llms_outline_answer() {
        let search = json_at("/api/search.json?q=0x8a");
        assert_eq!(search["exact"][0]["url"], "/wires/0x8a");
        assert!(search["total"].as_u64().unwrap() > 0);
        let search = json_at("/api/search.json?q=equip+item&kind=cards");
        assert_eq!(search["groups"].as_array().unwrap().len(), 1);
        assert_eq!(search["groups"][0]["kind"], "cards");
        let (status, text) = get("/llms.txt");
        assert_eq!(status, Status::Ok);
        assert!(text.contains("/api/progress.json") && text.contains("/stability"));
    }
    #[test]
    fn the_first_page_shows_the_counted_totals() {
        let archive = site().archive().unwrap();
        let now = archive.now();
        let served = now.server.get(crate::record::Server::Verified);
        let share = crate::archive::percent(served, now.capabilities);
        let (_, body) = get("/");
        let figure = format!(
            "<b>{served}</b> of {} <span>{share}</span>",
            now.capabilities
        );
        assert!(body.contains(&figure), "{figure}");
        let next = archive.documents["STATUS.md"].text.contains("## Next step");
        assert_eq!(body.contains("<h2>Next step"), next);
    }
}
