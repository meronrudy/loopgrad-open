use crate::value::AttrValue;
use indexmap::IndexMap;
use serde::{Deserialize, Serialize};
use thiserror::Error;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum CardinalityRule {
    Exact(u16),
    Range { min: u16, max: u16 },
    AtLeast(u16),
}

impl CardinalityRule {
    pub fn accepts(&self, n: usize) -> bool {
        match *self {
            Self::Exact(k) => n == k as usize,
            Self::Range { min, max } => (min as usize..=max as usize).contains(&n),
            Self::AtLeast(k) => n >= k as usize,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum AttrType {
    I64,
    F64,
    Bool,
    Str,
}

impl AttrType {
    pub fn accepts(&self, v: &AttrValue) -> bool {
        matches!(
            (self, v),
            (AttrType::I64, AttrValue::I64(_))
                | (AttrType::F64, AttrValue::F64(_))
                | (AttrType::Bool, AttrValue::Bool(_))
                | (AttrType::Str, AttrValue::Str(_))
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AttrSpec {
    pub name: String,
    pub attr_type: AttrType,
    pub required: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EventSchema {
    pub name: String,
    pub cardinality: CardinalityRule,
    pub attrs: Vec<AttrSpec>,
}

#[derive(Debug, Error)]
pub enum SchemaRegistryError {
    #[error("unknown schema: {0}")]
    UnknownSchema(String),
    #[error("duplicate schema: {0}")]
    DuplicateSchema(String),
    #[error("cardinality violation for schema {schema}: got {got}")]
    CardinalityViolation { schema: String, got: usize },
    #[error("missing required attribute {attr} for schema {schema}")]
    MissingRequired { schema: String, attr: String },
    #[error("attribute type mismatch for {attr} in schema {schema}")]
    TypeMismatch { schema: String, attr: String },
}

#[derive(Debug, Default, Clone)]
pub struct SchemaRegistry {
    schemas: IndexMap<String, EventSchema>,
}

impl SchemaRegistry {
    pub fn register(&mut self, schema: EventSchema) -> Result<(), SchemaRegistryError> {
        if self.schemas.contains_key(&schema.name) {
            return Err(SchemaRegistryError::DuplicateSchema(schema.name));
        }
        self.schemas.insert(schema.name.clone(), schema);
        Ok(())
    }

    pub fn get(&self, name: &str) -> Result<&EventSchema, SchemaRegistryError> {
        self.schemas
            .get(name)
            .ok_or_else(|| SchemaRegistryError::UnknownSchema(name.to_string()))
    }

    pub fn len(&self) -> usize {
        self.schemas.len()
    }

    pub fn is_empty(&self) -> bool {
        self.schemas.is_empty()
    }

    pub fn all(&self) -> Vec<EventSchema> {
        self.schemas.values().cloned().collect()
    }

    pub fn validate(
        &self,
        schema_name: &str,
        vertices_len: usize,
        attrs: &IndexMap<String, AttrValue>,
    ) -> Result<(), SchemaRegistryError> {
        let schema = self.get(schema_name)?;
        if !schema.cardinality.accepts(vertices_len) {
            return Err(SchemaRegistryError::CardinalityViolation {
                schema: schema.name.clone(),
                got: vertices_len,
            });
        }
        for spec in &schema.attrs {
            match attrs.get(&spec.name) {
                Some(v) if spec.attr_type.accepts(v) => {}
                Some(_) => {
                    return Err(SchemaRegistryError::TypeMismatch {
                        schema: schema.name.clone(),
                        attr: spec.name.clone(),
                    })
                }
                None if spec.required => {
                    return Err(SchemaRegistryError::MissingRequired {
                        schema: schema.name.clone(),
                        attr: spec.name.clone(),
                    })
                }
                None => {}
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::{AttrSpec, AttrType, CardinalityRule, EventSchema, SchemaRegistry};
    use crate::value::AttrValue;
    use indexmap::IndexMap;

    #[test]
    fn schema_validation_rejects_missing_required_attr() {
        let mut registry = SchemaRegistry::default();
        registry
            .register(EventSchema {
                name: "test".to_string(),
                cardinality: CardinalityRule::Exact(2),
                attrs: vec![AttrSpec {
                    name: "weight".to_string(),
                    attr_type: AttrType::F64,
                    required: true,
                }],
            })
            .unwrap();

        let attrs = IndexMap::new();
        let err = registry.validate("test", 2, &attrs).unwrap_err();
        assert!(err.to_string().contains("missing required attribute"));
    }

    #[test]
    fn schema_validation_accepts_matching_attr_type() {
        let mut registry = SchemaRegistry::default();
        registry
            .register(EventSchema {
                name: "test".to_string(),
                cardinality: CardinalityRule::AtLeast(1),
                attrs: vec![AttrSpec {
                    name: "flag".to_string(),
                    attr_type: AttrType::Bool,
                    required: true,
                }],
            })
            .unwrap();

        let attrs = IndexMap::from([("flag".to_string(), AttrValue::Bool(true))]);
        registry.validate("test", 1, &attrs).unwrap();
    }
}
