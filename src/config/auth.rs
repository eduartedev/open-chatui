use laravel::config::Section;

#[derive(Debug, Clone, Section)]
pub struct AuthConfig {
    /// When true, chat routes require a signed-in session (`Authenticate`).
    /// When false (default), guests use the seeded Local Owner via `current_owner()`.
    #[env("AUTH_REQUIRED", default = false)]
    pub required: bool,
}
