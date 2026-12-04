use serde::ser::{Serialize, SerializeStruct, Serializer};

/// Error de aplicación con mensaje en español apto para mostrar al usuario.
#[derive(Debug, thiserror::Error)]
pub enum AppError {
    #[error("{0}")]
    Message(String),
    #[error("No tienes permiso para esta acción.")]
    Forbidden,
    #[error("Debes iniciar sesión para continuar.")]
    NotAuthenticated,
    #[error("No se encontró el registro solicitado.")]
    NotFound,
    #[error("Los datos no son válidos: {0}")]
    Validation(String),
    #[error("No se pudo acceder a la base de datos.")]
    Database(#[from] rusqlite::Error),
    #[error("No se pudo leer o escribir el archivo.")]
    Io(#[from] std::io::Error),
    #[error("Error interno: {0}")]
    Internal(String),
}

pub type AppResult<T> = Result<T, AppError>;

impl AppError {
    pub fn validation(msg: impl Into<String>) -> Self {
        AppError::Validation(msg.into())
    }

    pub fn code(&self) -> &'static str {
        match self {
            AppError::Message(_) => "message",
            AppError::Forbidden => "forbidden",
            AppError::NotAuthenticated => "not_authenticated",
            AppError::NotFound => "not_found",
            AppError::Validation(_) => "validation",
            AppError::Database(_) => "database",
            AppError::Io(_) => "io",
            AppError::Internal(_) => "internal",
        }
    }

    /// Detalle técnico para el log (nunca se muestra en la interfaz).
    pub fn technical(&self) -> Option<String> {
        match self {
            AppError::Database(e) => Some(format!("SQLite: {e}")),
            AppError::Io(e) => Some(format!("IO: {e}")),
            AppError::Internal(e) => Some(e.clone()),
            _ => None,
        }
    }
}

impl Serialize for AppError {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let mut s = serializer.serialize_struct("AppError", 2)?;
        s.serialize_field("code", self.code())?;
        s.serialize_field("message", &self.to_string())?;
        s.end()
    }
}

impl From<serde_json::Error> for AppError {
    fn from(e: serde_json::Error) -> Self {
        AppError::Internal(format!("JSON: {e}"))
    }
}

impl From<argon2::password_hash::Error> for AppError {
    fn from(_: argon2::password_hash::Error) -> Self {
        AppError::Internal("No se pudo procesar la contraseña.".into())
    }
}
