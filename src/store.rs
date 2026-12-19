use rusqlite::{Connection, OpenFlags, Result};
use std::{
    path::Path,
    sync::mpsc::{Receiver, RecvTimeoutError, Sender},
    time::Duration,
};

#[derive(Clone, Debug, PartialEq)]
pub struct Thread {
    pub id: String,
    pub title: String,
    pub project: String,
    pub state: String,
}
#[derive(Default, PartialEq)]
pub struct Snapshot {
    pub threads: Vec<Thread>,
    pub selected: String,
    pub messages: Vec<(String, String)>,
}
pub fn connect(path: &Path) -> Result<Connection> {
    Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)
}
fn snapshot(db: &mut Connection, chosen: &str) -> Result<Snapshot> {
    let tx = db.transaction()?;
    let threads=tx.prepare_cached("SELECT t.thread_id,t.title,p.title,
 CASE WHEN EXISTS(SELECT 1 FROM orchestration_v2_projection_runtime_requests q WHERE q.thread_id=t.thread_id AND q.status='pending' AND q.resolved_at IS NULL) THEN 'Needs input'
 WHEN r.status='running' THEN 'Working' WHEN r.status='failed' THEN 'Failed' ELSE 'Recent' END AS state
 FROM orchestration_v2_projection_threads t JOIN projection_projects p USING(project_id)
 LEFT JOIN orchestration_v2_projection_runs r ON r.run_id=(SELECT run_id FROM orchestration_v2_projection_runs WHERE thread_id=t.thread_id ORDER BY ordinal DESC LIMIT 1)
 WHERE t.deleted_at IS NULL AND t.archived_at IS NULL AND p.deleted_at IS NULL AND p.archived_at IS NULL
 ORDER BY state='Needs input' DESC,state='Working' DESC,t.updated_at DESC,t.thread_id")?
 .query_map([],|r|Ok(Thread{id:r.get(0)?,title:r.get(1)?,project:r.get(2)?,state:r.get(3)?}))?.collect::<Result<Vec<_>>>()?;
    let selected = threads
        .iter()
        .find(|t| t.id == chosen)
        .or(threads.first())
        .map(|t| t.id.clone())
        .unwrap_or_default();
    let mut messages=tx.prepare_cached("SELECT role,coalesce(json_extract(payload_json,'$.text'),'') FROM orchestration_v2_projection_messages WHERE thread_id=? ORDER BY created_at DESC,rowid DESC LIMIT 60")?
 .query_map([&selected],|r|Ok((r.get(0)?,r.get(1)?)))?.collect::<Result<Vec<_>>>()?;
    messages.reverse();
    Ok(Snapshot {
        threads,
        selected,
        messages,
    })
}
pub fn run(path: &Path, requests: Receiver<String>, out: Sender<Result<Snapshot>>) {
    let mut db = match connect(path) {
        Ok(db) => db,
        Err(e) => {
            let _ = out.send(Err(e));
            return;
        }
    };
    let mut selected = String::new();
    let mut version = None;
    loop {
        let current = db
            .query_row("PRAGMA data_version", [], |r| r.get::<_, i64>(0))
            .ok();
        if current.is_none() || current != version {
            let result = snapshot(&mut db, &selected);
            if let Ok(ref snap) = result {
                selected.clone_from(&snap.selected);
                version = current
            }
            if out.send(result).is_err() {
                break;
            }
        }
        match requests.recv_timeout(Duration::from_secs(1)) {
            Ok(id) => {
                selected = id;
                version = None
            }
            Err(RecvTimeoutError::Disconnected) => break,
            Err(RecvTimeoutError::Timeout) => {}
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn missing_database_is_not_created() {
        let path = std::env::temp_dir().join(format!("falala-missing-{}", std::process::id()));
        assert!(connect(&path).is_err());
        assert!(!path.exists());
    }
    #[test]
    fn threads_prioritize_requests_and_isolate_messages() {
        let mut db = Connection::open_in_memory().unwrap();
        db.execute_batch("CREATE TABLE projection_projects(project_id,title,deleted_at,archived_at);
 INSERT INTO projection_projects VALUES(1,'Project',null,null);
 CREATE TABLE orchestration_v2_projection_threads(project_id,thread_id,title,updated_at,deleted_at,archived_at);
 INSERT INTO orchestration_v2_projection_threads VALUES(1,'a','A',2,null,null),(1,'b','B',1,null,null);
 CREATE TABLE orchestration_v2_projection_runtime_requests(thread_id,status,resolved_at);
 INSERT INTO orchestration_v2_projection_runtime_requests VALUES('b','pending',null);
 CREATE TABLE orchestration_v2_projection_runs(thread_id,ordinal,run_id,status);
 CREATE TABLE orchestration_v2_projection_messages(thread_id,role,payload_json,created_at);
 INSERT INTO orchestration_v2_projection_messages VALUES('a','user','{}',1);").unwrap();
        let first = snapshot(&mut db, "").unwrap();
        assert_eq!(first.selected, "b");
        assert!(first.messages.is_empty());
        assert_eq!(snapshot(&mut db, "a").unwrap().messages.len(), 1);
    }
}
