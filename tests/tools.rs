use app::services::tools::ToolRegistry;

#[laravel::test]
async fn tool_registry_starts_empty(_app: laravel::Application) {
    let registry = ToolRegistry::new();
    assert!(registry.is_empty());
    assert!(registry.list().is_empty());
}
