use std::collections::BTreeMap;
use std::sync::Arc;

use parking_lot::RwLock;

use crate::component::Component;
use crate::component_dependency::ComponentDependency;
use crate::component_id::ComponentId;
use crate::component_inventory::ComponentInventory;
use crate::component_layout_hints::ComponentLayoutHints;
use crate::component_metrics::ComponentMetrics;

/// Shared registry for components discovered or declared by an embedding application.
#[derive(Clone, Default)]
pub struct CutawayRegistry {
    inner: Arc<RwLock<CutawayRegistryInner>>,
}

#[derive(Default)]
struct CutawayRegistryInner {
    components: Vec<ComponentDescription>,
    dependencies: Vec<DependencyDescription>,
}

/// Mutable component description used while registering a component.
#[derive(Clone, Default, Debug, PartialEq)]
pub struct ComponentDescription {
    id: Option<ComponentId>,
    name: Option<String>,
    status: Option<String>,
    description: Option<String>,
    tags: Vec<String>,
    level: Option<u32>,
    metrics: Option<ComponentMetrics>,
    configuration: BTreeMap<String, String>,
    key_configuration: BTreeMap<String, String>,
}

impl ComponentDescription {
    /// Sets the stable component identifier.
    pub fn set_id(&mut self, id: impl Into<ComponentId>) {
        self.id = Some(id.into());
    }

    /// Sets the human-readable component name.
    pub fn set_name(&mut self, name: impl Into<String>) {
        self.name = Some(name.into());
    }

    /// Sets the current known health state.
    pub fn set_status(&mut self, status: impl Into<String>) {
        self.status = Some(status.into());
    }

    /// Sets a short human-readable summary.
    pub fn set_description(&mut self, description: impl Into<String>) {
        self.description = Some(description.into());
    }

    /// Adds a label for filtering and grouping.
    pub fn add_tag(&mut self, tag: impl Into<String>) {
        self.tags.push(tag.into());
    }

    /// Sets the preferred graph hierarchy level.
    pub fn set_level(&mut self, level: u32) {
        self.level = Some(level);
    }

    /// Sets lightweight runtime metrics.
    pub fn set_metrics(&mut self, latency_ms: u32, requests_per_minute: u32, error_rate: f32) {
        self.metrics = Some(ComponentMetrics {
            latency_ms,
            requests_per_minute,
            error_rate,
        });
    }

    /// Adds a non-secret configuration value.
    pub fn set_configuration(&mut self, key: impl Into<String>, value: impl Into<String>) {
        self.configuration.insert(key.into(), value.into());
    }

    /// Adds a high-signal non-secret configuration value for graph labels.
    pub fn set_key_configuration(&mut self, key: impl Into<String>, value: impl Into<String>) {
        let key = key.into();
        let value = value.into();

        self.configuration.insert(key.clone(), value.clone());
        self.key_configuration.insert(key, value);
    }
}

/// Mutable dependency description used while registering a dependency edge.
#[derive(Clone, Default, Debug, PartialEq, Eq)]
pub struct DependencyDescription {
    from: Option<ComponentId>,
    to: Option<ComponentId>,
    label: Option<String>,
}

impl DependencyDescription {
    /// Sets the source component ID.
    pub fn set_from(&mut self, from: impl Into<ComponentId>) {
        self.from = Some(from.into());
    }

    /// Sets the target component ID.
    pub fn set_to(&mut self, to: impl Into<ComponentId>) {
        self.to = Some(to.into());
    }

    /// Sets a short display label for graph edges.
    pub fn set_label(&mut self, label: impl Into<String>) {
        self.label = Some(label.into());
    }
}

impl CutawayRegistry {
    /// Registers a component description.
    pub fn register_component(&self, f: impl FnOnce(&mut ComponentDescription)) {
        let mut component = ComponentDescription::default();
        f(&mut component);
        self.inner.write().components.push(component);
    }

    /// Registers a dependency edge between two components.
    pub fn register_dependency(&self, f: impl FnOnce(&mut DependencyDescription)) {
        let mut dependency = DependencyDescription::default();
        f(&mut dependency);
        self.inner.write().dependencies.push(dependency);
    }

    /// Creates a serializable inventory snapshot from the current registry contents.
    pub fn component_inventory(
        &self,
        environment: impl Into<String>,
        include_metrics: bool,
        include_configuration: bool,
    ) -> ComponentInventory {
        let inner = self.inner.read();

        let components = inner
            .components
            .iter()
            .enumerate()
            .map(|(index, component)| {
                component.to_component(index, include_metrics, include_configuration)
            })
            .collect();

        let dependencies = inner
            .dependencies
            .iter()
            .filter_map(DependencyDescription::to_dependency)
            .collect();

        ComponentInventory {
            inventory_id: "inv_registry_01".to_string(),
            generated_at: "2026-06-11T10:45:00Z".to_string(),
            environment: environment.into(),
            components,
            dependencies,
        }
    }
}

impl ComponentDescription {
    fn to_component(
        &self,
        index: usize,
        include_metrics: bool,
        include_configuration: bool,
    ) -> Component {
        Component {
            id: self
                .id
                .clone()
                .unwrap_or_else(|| format!("component-{index}").into()),
            name: self
                .name
                .clone()
                .unwrap_or_else(|| "Unnamed Component".to_string()),
            status: self.status.clone().unwrap_or_else(|| "unknown".to_string()),
            description: self.description.clone(),
            tags: self.tags.clone(),
            layout_hints: self
                .level
                .map(|level| ComponentLayoutHints { level: Some(level) }),
            metrics: include_metrics.then(|| self.metrics.clone()).flatten(),
            configuration: include_configuration
                .then(|| self.configuration.clone())
                .filter(|configuration| !configuration.is_empty()),
            key_configuration: include_configuration
                .then(|| self.key_configuration.clone())
                .filter(|configuration| !configuration.is_empty()),
        }
    }
}

impl DependencyDescription {
    fn to_dependency(&self) -> Option<ComponentDependency> {
        Some(ComponentDependency {
            from: self.from.clone()?,
            to: self.to.clone()?,
            label: self.label.clone(),
        })
    }
}

#[cfg(test)]
mod tests {
    use crate::registry::CutawayRegistry;

    #[test]
    fn creates_inventory_from_registered_components() {
        let registry = CutawayRegistry::default();

        registry.register_component(|component| {
            component.set_id("api-gateway");
            component.set_name("API Gateway");
            component.set_status("healthy");
            component.set_description("Routes requests into the system.");
            component.add_tag("edge");
            component.set_level(0);
            component.set_metrics(18, 1850, 0.03);
            component.set_configuration("runtime", "container");
            component.set_key_configuration("region", "eu-central-1");
        });

        let inventory = registry.component_inventory("local", true, true);

        assert_eq!(inventory.environment, "local");
        assert_eq!(inventory.components[0].id, "api-gateway");
        assert_eq!(inventory.components[0].name, "API Gateway");
        assert_eq!(inventory.components[0].status, "healthy");
        assert_eq!(inventory.components[0].tags, vec!["edge"]);
        assert_eq!(
            inventory.components[0]
                .layout_hints
                .as_ref()
                .and_then(|hints| hints.level),
            Some(0)
        );
        assert!(inventory.components[0].metrics.is_some());
        assert!(inventory.components[0].configuration.is_some());
        assert_eq!(
            inventory.components[0]
                .key_configuration
                .as_ref()
                .and_then(|configuration| configuration.get("region")),
            Some(&"eu-central-1".to_string())
        );
    }

    #[test]
    fn creates_inventory_from_registered_dependencies() {
        let registry = CutawayRegistry::default();

        registry.register_dependency(|dependency| {
            dependency.set_from("api-gateway");
            dependency.set_to("component-catalog");
            dependency.set_label("queries");
        });

        let inventory = registry.component_inventory("local", true, true);

        assert_eq!(inventory.dependencies[0].from, "api-gateway");
        assert_eq!(inventory.dependencies[0].to, "component-catalog");
        assert_eq!(inventory.dependencies[0].label.as_deref(), Some("queries"));
    }
}
