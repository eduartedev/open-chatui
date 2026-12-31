use std::ops::Deref;

use laravel::auth::{Access, policy};
use laravel::crypt::Encrypted;
use laravel::db;
use laravel::model::{BelongsTo, Faker, HasMany, IntoCreate, create, factory, model};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::de::Error as DeError;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::Value;

use crate::models::{Chat, User};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProviderModel {
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vision: Option<bool>,
}

/// Provider model list stored in JSON. Accepts legacy `["model-id", …]` and `{ name, vision }[]`.
#[derive(Clone, Debug, PartialEq, Eq, db::Json)]
pub struct ProviderModels(pub Vec<ProviderModel>);

impl ProviderModels {
    pub fn new(models: Vec<ProviderModel>) -> Self {
        Self(models)
    }
}

impl Default for ProviderModels {
    fn default() -> Self {
        Self(Vec::new())
    }
}

impl Deref for ProviderModels {
    type Target = [ProviderModel];

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl Serialize for ProviderModels {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        self.0.serialize(serializer)
    }
}

impl<'de> Deserialize<'de> for ProviderModels {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let value = Value::deserialize(deserializer)?;
        let Some(array) = value.as_array() else {
            return Err(DeError::custom("models must be a JSON array"));
        };

        let mut models = Vec::with_capacity(array.len());
        for entry in array {
            if let Some(name) = entry.as_str() {
                models.push(ProviderModel {
                    name: name.to_string(),
                    vision: None,
                });
                continue;
            }

            let model: ProviderModel = serde_json::from_value(entry.clone()).map_err(DeError::custom)?;
            models.push(model);
        }

        Ok(Self(models))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum ProviderDriver {
    OpenaiCompatible,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, db::Json)]
pub struct ProviderCapabilities {
    pub streaming: bool,
    pub tools: bool,
    pub vision: bool,
}

impl Default for ProviderCapabilities {
    fn default() -> Self {
        Self {
            streaming: true,
            tools: false,
            vision: false,
        }
    }
}

#[model]
pub struct Provider {
    pub id: u64,
    pub user_id: u64,
    pub name: String,
    pub driver: ProviderDriver,
    pub base_url: String,
    #[serde(skip)]
    pub api_key: Encrypted<String>,
    #[default]
    pub models: ProviderModels,
    #[default]
    pub capabilities: ProviderCapabilities,
    #[default]
    pub enabled: bool,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub user: BelongsTo<User>,
    #[has_many]
    pub chats: HasMany<Chat>,
}

pub struct ProviderPolicy;

#[policy]
impl ProviderPolicy {
    pub fn view_any(_user: &User) -> bool {
        true
    }

    pub fn view(user: &User, provider: &Provider) -> Access {
        Self::owns(user, provider)
    }

    pub fn create(_user: &User) -> bool {
        true
    }

    pub fn update(user: &User, provider: &Provider) -> Access {
        Self::owns(user, provider)
    }

    pub fn delete(user: &User, provider: &Provider) -> Access {
        Self::owns(user, provider)
    }
}

impl ProviderPolicy {
    fn owns(user: &User, provider: &Provider) -> Access {
        if user.id == provider.user_id {
            Access::allow()
        } else {
            Access::deny_as_not_found()
        }
    }
}

#[factory(Provider)]
pub struct ProviderFactory;

impl ProviderFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Provider> {
        create!(Provider {
            user: User::factory(),
            name: fake.company(),
            driver: ProviderDriver::OpenaiCompatible,
            base_url: "https://api.openai.com/v1",
            api_key: "sk-test-key",
            models: ProviderModels(vec![ProviderModel {
                name: "gpt-4o-mini".into(),
                vision: None,
            }]),
            capabilities: ProviderCapabilities::default(),
        })
    }

    pub fn disabled(self) -> Self {
        self.state(|provider, _| provider.enabled(false))
    }
}

#[cfg(test)]
mod tests {
    use super::ProviderModels;

    #[test]
    fn provider_models_deserializes_legacy_string_array() {
        let json = r#"["jaahas/qwen3.5-uncensored:4b", "llama3.2"]"#;
        let models: ProviderModels = serde_json::from_str(json).expect("legacy models json");
        assert_eq!(models[0].name, "jaahas/qwen3.5-uncensored:4b");
        assert!(models[0].vision.is_none());
        assert_eq!(models[1].name, "llama3.2");
    }
}
