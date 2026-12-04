use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard};

use rusqlite::{Connection, TransactionBehavior};
use tauri::AppHandle;

use crate::db;
use crate::error::{AppError, AppResult};
use crate::models::{Role, Session};

/// Estado compartido de la aplicación. La conexión SQLite vive únicamente aquí
/// y nunca se expone al frontend.
pub struct AppState {
    db: Mutex<Option<Connection>>,
    session: Mutex<Option<Session>>,
    pub db_path: PathBuf,
    pub data_dir: PathBuf,
    pub backups_dir: PathBuf,
    #[allow(dead_code)]
    log_guard: Mutex<Option<tracing_appender::non_blocking::WorkerGuard>>,
}

impl AppState {
    pub fn new(app: &AppHandle) -> AppResult<Self> {
        let data_dir = db::data_dir(app)?;
        std::fs::create_dir_all(&data_dir)?;
        let backups_dir = data_dir.join("backups");
        std::fs::create_dir_all(&backups_dir)?;
        let db_path = data_dir.join("carnigest.db");

        let mut conn = db::open(&db_path)?;
        db::migrate(&mut conn)?;
        db::ensure_defaults(&conn)?;

        let log_guard = crate::logging::init(&data_dir);

        tracing::info!("Base de datos abierta en {}", db_path.display());

        Ok(Self {
            db: Mutex::new(Some(conn)),
            session: Mutex::new(None),
            db_path,
            data_dir,
            backups_dir,
            log_guard: Mutex::new(log_guard),
        })
    }

    fn lock_db(&self) -> MutexGuard<'_, Option<Connection>> {
        self.db.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    pub fn with_conn<T>(&self, f: impl FnOnce(&Connection) -> AppResult<T>) -> AppResult<T> {
        let guard = self.lock_db();
        let conn = guard
            .as_ref()
            .ok_or_else(|| AppError::Internal("La base de datos está cerrada.".into()))?;
        f(conn)
    }

    pub fn with_tx<T>(&self, f: impl FnOnce(&rusqlite::Transaction) -> AppResult<T>) -> AppResult<T> {
        let mut guard = self.lock_db();
        let conn = guard
            .as_mut()
            .ok_or_else(|| AppError::Internal("La base de datos está cerrada.".into()))?;
        let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let value = f(&tx)?;
        tx.commit()?;
        Ok(value)
    }

    /// Sustituye el fichero de base de datos (restauración de copia).
    pub fn replace_database(&self, source: &std::path::Path) -> AppResult<()> {
        let mut guard = self.lock_db();
        if let Some(conn) = guard.take() {
            db::checkpoint(&conn);
            drop(conn);
        }
        // Se eliminan los auxiliares WAL/SHM actuales antes de copiar.
        for suffix in ["-wal", "-shm"] {
            let aux = PathBuf::from(format!("{}{}", self.db_path.display(), suffix));
            if aux.exists() {
                let _ = std::fs::remove_file(aux);
            }
        }
        std::fs::copy(source, &self.db_path)?;
        let mut conn = db::open(&self.db_path)?;
        db::migrate(&mut conn)?;
        db::ensure_defaults(&conn)?;
        *guard = Some(conn);
        Ok(())
    }

    pub fn close_database(&self) {
        let mut guard = self.lock_db();
        if let Some(conn) = guard.take() {
            db::checkpoint(&conn);
        }
    }

    pub fn session(&self) -> Option<Session> {
        self.session
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .clone()
    }

    pub fn set_session(&self, session: Option<Session>) {
        *self.session.lock().unwrap_or_else(|p| p.into_inner()) = session;
    }

    pub fn require_session(&self) -> AppResult<Session> {
        self.session().ok_or(AppError::NotAuthenticated)
    }

    pub fn require_role(&self, roles: &[Role]) -> AppResult<Session> {
        let session = self.require_session()?;
        if roles.contains(&session.role) {
            Ok(session)
        } else {
            Err(AppError::Forbidden)
        }
    }

    pub fn require_admin(&self) -> AppResult<Session> {
        self.require_role(&[Role::Admin])
    }

    pub fn require_management(&self) -> AppResult<Session> {
        self.require_role(&[Role::Admin, Role::Encargado])
    }
}
