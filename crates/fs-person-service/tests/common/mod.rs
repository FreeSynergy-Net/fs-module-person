//! Shared by the tests: a real service in a temporary folder, a page of records, one `invoke`.
#![allow(dead_code)]

pub mod host_world;

use std::sync::Arc;

use fs_kernel_interfaces::common_capnp::cursor;
use fs_kernel_interfaces::formsource_capnp::form_source;
use fs_objects::TursoStore;
use fs_person::PersonStore;
use fs_person_service::{Owner, PersonCore, PersonService};
use fs_rpc::{OsUserIsPerson, Ports};
use tokio::sync::oneshot;

pub type Repo = Arc<PersonStore<TursoStore>>;
/// A service over an in-memory store; the repo is returned so a test can look into the store (the log, the rows).
pub async fn serve(dir: &std::path::Path) -> (std::path::PathBuf, Repo, oneshot::Sender<()>) {
    let repo = Arc::new(PersonStore(TursoStore::open_in_memory().await.unwrap()));
    let service = open(repo.clone()).await;
    let (socket, stop) = serve_service(dir, service).await;
    (socket, repo, stop)
}

/// The same over the service a test built (other ports, other rules): bound on `person.sock` in `dir`.
pub async fn serve_service<R: fs_person::PersonRepo + 'static>(
    dir: &std::path::Path,
    service: PersonService<R>,
) -> (std::path::PathBuf, oneshot::Sender<()>) {
    let socket = dir.join("person.sock");
    let bound = crate::at_support::at(&socket).listen().await.unwrap();
    let (stop, stopped) = oneshot::channel::<()>();
    tokio::task::spawn_local(async move {
        let _ = fs_rpc::serve_callers(bound, service, async {
            let _ = stopped.await;
        })
        .await;
    });
    (socket, stop)
}

/// The records of one page: id, the commands the record may run, the values by field name; and the commands of the set.
/// One record: id, the commands it may run, the values by field name.
pub type Row = (String, Vec<String>, Vec<(String, String)>);

pub struct Page {
    pub rows: Vec<Row>,
    /// The `revision` of each row (same order as `rows`; empty text = the row carries none).
    pub revisions: Vec<String>,
    pub may: Vec<String>,
}

pub async fn page(source: &form_source::Client, form: &str) -> Result<Page, capnp::Error> {
    let mut request = source.page_request();
    {
        let mut p = request.get();
        p.set_form(form);
        p.set_limit(100);
        let _: cursor::Builder<'_> = p.init_cursor();
    }
    let answer = request.send().promise.await?;
    let page = answer.get()?.get_page()?;
    let texts = |l: capnp::text_list::Reader<'_>| {
        l.iter()
            .map(|t| t?.to_string().map_err(capnp::Error::from))
            .collect::<capnp::Result<Vec<_>>>()
    };
    let mut rows = Vec::new();
    let mut revisions = Vec::new();
    for r in page.get_records()? {
        revisions.push(r.get_revision()?.to_string()?);
        let values = r
            .get_values()?
            .iter()
            .map(|v| Ok((v.get_path()?.to_string()?, v.get_text()?.to_string()?)))
            .collect::<capnp::Result<Vec<_>>>()?;
        rows.push((r.get_id()?.to_string()?, texts(r.get_may()?)?, values));
    }
    Ok(Page {
        rows,
        revisions,
        may: texts(page.get_may()?)?,
    })
}

/// The answer of one `invoke`.
#[derive(Debug, PartialEq, Eq)]
pub struct Answer {
    pub failed: bool,
    pub kind: String,
    pub record: String,
    pub text: String,
    /// The reason of a refusal (empty when the call went through).
    pub detail: String,
}

pub async fn invoke(
    source: &form_source::Client,
    command: &str,
    record: &str,
    pairs: &[(&str, &str)],
) -> Answer {
    invoke_expect(source, command, record, pairs, "").await
}

/// One call that also sends `expect` (the revision the caller saw; empty = none, then it is plain `invoke`, else `invokeIf`).
pub async fn invoke_expect(
    source: &form_source::Client,
    command: &str,
    record: &str,
    pairs: &[(&str, &str)],
    expect: &str,
) -> Answer {
    macro_rules! run {
        ($request:ident, |$q:ident| $set:expr) => {{
            {
                let mut p = $request.get();
                p.set_command(command);
                p.set_record(record);
                let mut args = p.reborrow().init_args(u32::try_from(pairs.len()).unwrap());
                for (i, (k, v)) in pairs.iter().enumerate() {
                    let mut a = args.reborrow().get(u32::try_from(i).unwrap());
                    a.set_path(k);
                    a.set_text(v);
                }
                let $q = &mut p;
                let () = $set;
            }
            let answer = $request.send().promise.await.unwrap();
            let answer = answer.get().unwrap();
            let text = |r: capnp::Result<capnp::text::Reader<'_>>| r.unwrap().to_string().unwrap();
            Answer {
                failed: answer.get_failed(),
                kind: text(answer.get_problem().unwrap().get_type()),
                record: text(answer.get_result().unwrap().get_record()),
                text: text(answer.get_result().unwrap().get_text()),
                detail: text(answer.get_problem().unwrap().get_detail()),
            }
        }};
    }
    if expect.is_empty() {
        let mut request = source.invoke_request();
        run!(request, |_q| ())
    } else {
        let mut request = source.invoke_if_request();
        run!(request, |q| q.set_expect(expect))
    }
}

pub fn field<'a>(row: &'a Row, name: &str) -> &'a str {
    row.2
        .iter()
        .find(|(p, _)| p == name)
        .map_or("", |(_, t)| t.as_str())
}

/// One page with scope, cursor and limit; what the wire says of it.
pub struct Shown {
    pub rows: Vec<Row>,
    /// The `revision` of each row (same order as `rows`; empty text = the row carries none).
    pub revisions: Vec<String>,
    pub may: Vec<String>,
    pub total: Option<u64>,
    pub next: String,
    /// The echo of the type that answered (`type` of the answer); empty = the service did not read `type`.
    pub answered: String,
}

pub async fn page_with(
    source: &form_source::Client,
    form: &str,
    scope: &str,
    cursor: &str,
    limit: u32,
) -> Result<Shown, capnp::Error> {
    page_typed(source, "", form, scope, cursor, limit).await
}

/// [`page_with`] as the asker of the source of type `source_type` (empty = names none).
pub async fn page_typed(
    source: &form_source::Client,
    source_type: &str,
    form: &str,
    scope: &str,
    cursor: &str,
    limit: u32,
) -> Result<Shown, capnp::Error> {
    let mut request = source.page_request();
    {
        let mut p = request.get();
        p.set_type(source_type);
        p.set_form(form);
        p.set_scope(scope);
        p.set_limit(limit);
        p.init_cursor().set_opaque(cursor.as_bytes());
    }
    let answer = request.send().promise.await?;
    let answer = answer.get()?;
    let next = String::from_utf8(answer.get_next()?.get_opaque()?.to_vec()).unwrap();
    let page = answer.get_page()?;
    let texts = |l: capnp::text_list::Reader<'_>| {
        l.iter()
            .map(|t| t?.to_string().map_err(capnp::Error::from))
            .collect::<capnp::Result<Vec<_>>>()
    };
    let mut rows = Vec::new();
    let mut revisions = Vec::new();
    for r in page.get_records()? {
        revisions.push(r.get_revision()?.to_string()?);
        let values = r
            .get_values()?
            .iter()
            .map(|v| Ok((v.get_path()?.to_string()?, v.get_text()?.to_string()?)))
            .collect::<capnp::Result<Vec<_>>>()?;
        rows.push((r.get_id()?.to_string()?, texts(r.get_may()?)?, values));
    }
    Ok(Shown {
        rows,
        revisions,
        may: texts(page.get_may()?)?,
        total: page.get_has_total().then(|| page.get_total()),
        next,
        answered: answer.get_type()?.to_string()?,
    })
}

/// The values of one path of a row, in order (a repeated value comes several times).
pub fn all<'a>(row: &'a Row, name: &str) -> Vec<&'a str> {
    row.2
        .iter()
        .filter(|(p, _)| p == name)
        .map(|(_, t)| t.as_str())
        .collect()
}

/// A store with the sample anchor and the eleven sample profiles of `fs_person::sample_profiles` (written the way a person would).
pub async fn seeded() -> Repo {
    use fs_objects::{By, Envelope, Store, StoredObject, Write};
    use fs_person::{CONTENT_TYPE, MeRepo, PROFILE_TYPE, sample_anchor, sample_profiles};
    let repo = Arc::new(PersonStore(TursoStore::open_in_memory().await.unwrap()));
    let anchor = sample_anchor();
    repo.create_me_as(anchor.clone()).await.unwrap();
    let writes = sample_profiles()
        .iter()
        .map(|p| {
            let mut e = Envelope::new(PROFILE_TYPE, p.card.display_name());
            e.id = p.id;
            e.describes.clone_from(&p.describes);
            Write::Put {
                object: StoredObject::new(e, CONTENT_TYPE, p.card.to_value()),
                expect: None,
            }
        })
        .collect();
    let by = By::new(anchor.urn(), anchor.person_ref());
    repo.0.write_by(&by, writes).await.unwrap();
    repo
}

/// The first lock, fs-rpc: a read of a bot without a run is refused at the door, before the module is asked.
pub fn refused_at_the_door<T>(answer: Result<T, capnp::Error>) {
    let why = answer.err().expect("the door let a bot read").to_string();
    assert!(why.contains("403\u{1f}form-source-forbidden"), "{why}");
    assert!(why.contains("outside profile: no profile"), "{why}");
}

/// The service of a test over `repo` BEFORE any birth, the OS user being the person: the pieces put together by hand, because
/// `build_over` always births "me" first.
pub async fn open<R: fs_person::PersonRepo + 'static>(repo: Arc<R>) -> PersonService<R> {
    let owner = Owner::read(&*repo).await.unwrap();
    let ports = Ports::new(OsUserIsPerson, owner.clone());
    PersonService::guarding(PersonCore::new(repo, owner), ports, |_| {})
}

/// The caller of the user who runs the test, as a composition root hands it to a module (`Start::self_caller`).
pub fn me() -> fs_kernel_way::Caller {
    fs_kernel_way::Caller::made_up(fs_rpc::own_user_id().expect("own user id"), None)
}

/// The start value of a program of this user over `data`: "the OS user is the person".
pub fn started(data: impl AsRef<std::path::Path>) -> fs_rpc::Start {
    fs_rpc::Start::new(checked(data), OsUserIsPerson).with_self_caller(me())
}

/// A data folder that went through the private-folder check (`Start::new` takes only that type).
pub fn checked(data: impl AsRef<std::path::Path>) -> fs_rpc::PrivateDataDir {
    fs_rpc::PrivateDataDir::prepare(data.as_ref()).expect("a private test folder")
}

/// The start value of a program whose data folder is never used ("the OS user is the person").
pub fn unused_start() -> fs_rpc::Start {
    fs_rpc::Start::new(unused_data(), OsUserIsPerson).with_self_caller(me())
}

/// A checked folder for a start that never uses its data.
pub fn unused_data() -> fs_rpc::PrivateDataDir {
    checked(tempfile::tempdir().expect("a temp folder").path())
}

pub mod seat;
