use std::collections::BTreeMap;
use std::sync::Arc;

use parking_lot::RwLock;

use crate::component::{
    Component, ComponentDependency, ComponentId, ComponentInventory, ComponentLayoutHints,
};
use crate::metric::{
    MetricDefinition, MetricHandle, MetricId, MetricSnapshot, MetricValueRef, MetricValueStore,
    MetricsUpdate,
};
use crate::task::{
    TaskDefinition, TaskExecutionOutcome, TaskExecutionSnapshotList, TaskExecutionStore,
    TaskHandle, TaskId, TaskPersistenceError, TaskPersistenceSink,
};

/// Shared registry for components discovered or declared by an embedding application.
#[derive(Clone, Default)]
pub struct CutawayRegistry {
    inner: Arc<RwLock<CutawayRegistryInner>>,
    metrics: MetricValueStore,
    task_executions: TaskExecutionStore,
}

#[derive(Default)]
struct CutawayRegistryInner {
    components: Vec<ComponentDescription>,
    dependencies: Vec<DependencyDescription>,
}

/// Mutable component description used while registering a component.
#[derive(Clone, Default, Debug)]
pub struct ComponentDescription {
    id: Option<ComponentId>,
    name: Option<String>,
    status: Option<String>,
    description: Option<String>,
    tags: Vec<String>,
    level: Option<u32>,
    metrics: Vec<MetricDescription>,
    tasks: Vec<TaskDescription>,
    configuration: BTreeMap<String, String>,
    key_configuration: BTreeMap<String, String>,
    metric_values: MetricValueStore,
    task_executions: TaskExecutionStore,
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

    /// Registers metric metadata and returns a handle for updating its value.
    pub fn register_metric(&mut self, f: impl FnOnce(&mut MetricDescription)) -> MetricHandle {
        let handle = self.metric_values.allocate();
        let mut metric = MetricDescription {
            handle: handle.clone(),
            ..MetricDescription::default()
        };

        f(&mut metric);
        self.metrics.push(metric);

        handle
    }

    /// Registers task metadata and returns a handle for beginning executions.
    pub fn register_task(&mut self, f: impl FnOnce(&mut TaskDescription)) -> TaskHandle {
        let mut task = TaskDescription::default();

        f(&mut task);

        if task.id.is_none() {
            task.id = Some(TaskId::generate());
        }

        let task_id = task.id.clone().expect("task ID should be assigned");
        self.tasks.push(task);

        TaskHandle::new(
            task_id,
            self.id
                .clone()
                .unwrap_or_else(|| ComponentId::from("unassigned-component")),
            self.task_executions.clone(),
        )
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

/// Mutable task description used while registering a component task.
#[derive(Clone, Default, Debug, PartialEq, Eq)]
pub struct TaskDescription {
    id: Option<TaskId>,
    label: Option<String>,
    description: Option<String>,
}

impl TaskDescription {
    /// Sets the stable task identifier.
    pub fn set_id(&mut self, id: impl Into<TaskId>) {
        self.id = Some(id.into());
    }

    /// Sets the human-readable task label.
    pub fn set_label(&mut self, label: impl Into<String>) {
        self.label = Some(label.into());
    }

    /// Sets a short human-readable task description.
    pub fn set_description(&mut self, description: impl Into<String>) {
        self.description = Some(description.into());
    }
}

/// Mutable metric description used while registering a component metric.
#[derive(Clone, Debug, PartialEq)]
pub struct MetricDescription {
    id: Option<MetricId>,
    label: Option<String>,
    description: Option<String>,
    unit: Option<String>,
    handle: MetricHandle,
}

impl Default for MetricDescription {
    fn default() -> Self {
        Self {
            id: None,
            label: None,
            description: None,
            unit: None,
            handle: MetricHandle::new(0, 0),
        }
    }
}

impl MetricDescription {
    /// Sets the stable metric identifier.
    pub fn set_id(&mut self, id: impl Into<MetricId>) {
        self.id = Some(id.into());
    }

    /// Sets the human-readable metric label.
    pub fn set_label(&mut self, label: impl Into<String>) {
        self.label = Some(label.into());
    }

    /// Sets a short human-readable metric description.
    pub fn set_description(&mut self, description: impl Into<String>) {
        self.description = Some(description.into());
    }

    /// Sets the display unit for this metric.
    pub fn set_unit(&mut self, unit: impl Into<String>) {
        self.unit = Some(unit.into());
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
    pub(crate) fn with_task_persistence(
        persistence: TaskPersistenceSink,
    ) -> Result<Self, TaskPersistenceError> {
        Ok(Self {
            inner: Arc::default(),
            metrics: MetricValueStore::default(),
            task_executions: TaskExecutionStore::with_persistence(persistence)?,
        })
    }

    /// Registers a component description.
    pub fn register_component<R>(&self, f: impl FnOnce(&mut ComponentDescription) -> R) -> R {
        let mut component = ComponentDescription {
            metric_values: self.metrics.clone(),
            task_executions: self.task_executions.clone(),
            ..ComponentDescription::default()
        };
        let result = f(&mut component);
        self.inner.write().components.push(component);
        result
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
        include_tasks: bool,
        include_configuration: bool,
    ) -> ComponentInventory {
        let inner = self.inner.read();

        let components = inner
            .components
            .iter()
            .enumerate()
            .map(|(index, component)| {
                component.to_component(index, include_metrics, include_tasks, include_configuration)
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

    /// Returns a guard for batching metric value updates.
    pub fn update_metrics(&self) -> MetricsUpdate {
        self.metrics.update()
    }

    /// Marks a metric handle as maintained by Cutaway's metric update worker.
    pub(crate) fn set_dropped_metric_events_metric(&self, handle: MetricHandle) {
        self.metrics.set_dropped_metric_events_metric(handle);
    }

    /// Creates a serializable snapshot of current metric values.
    pub fn metric_snapshot(
        &self,
        component_ids: &[ComponentId],
        metric_ids: &[MetricId],
    ) -> MetricSnapshot {
        let refs = {
            let inner = self.inner.read();
            inner.metric_value_refs(component_ids, metric_ids)
        };

        self.metrics.snapshot(&refs)
    }

    /// Creates a serializable snapshot of task executions.
    pub fn task_execution_snapshot(
        &self,
        component_ids: &[ComponentId],
        task_ids: &[TaskId],
        outcome: Option<TaskExecutionOutcome>,
        limit: Option<usize>,
    ) -> TaskExecutionSnapshotList {
        self.task_executions
            .snapshot(component_ids, task_ids, outcome, limit)
    }

    pub(crate) fn dropped_task_persistence_events(&self) -> u64 {
        self.task_executions.dropped_persistence_events()
    }
}

impl ComponentDescription {
    fn to_component(
        &self,
        index: usize,
        include_metrics: bool,
        include_tasks: bool,
        include_configuration: bool,
    ) -> Component {
        let id = self
            .id
            .clone()
            .unwrap_or_else(|| format!("component-{index}").into());

        Component {
            id: id.clone(),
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
            metrics: include_metrics
                .then(|| self.metric_definitions(id.clone(), index))
                .filter(|metrics| !metrics.is_empty()),
            tasks: include_tasks
                .then(|| self.task_definitions(id, index))
                .filter(|tasks| !tasks.is_empty()),
            configuration: include_configuration
                .then(|| self.configuration.clone())
                .filter(|configuration| !configuration.is_empty()),
            key_configuration: include_configuration
                .then(|| self.key_configuration.clone())
                .filter(|configuration| !configuration.is_empty()),
        }
    }

    fn metric_definitions(
        &self,
        component_id: ComponentId,
        component_index: usize,
    ) -> Vec<MetricDefinition> {
        self.metrics
            .iter()
            .enumerate()
            .map(|(metric_index, metric)| {
                metric.to_definition(component_id.clone(), component_index, metric_index)
            })
            .collect()
    }

    fn task_definitions(
        &self,
        component_id: ComponentId,
        component_index: usize,
    ) -> Vec<TaskDefinition> {
        self.tasks
            .iter()
            .enumerate()
            .map(|(task_index, task)| {
                task.to_definition(component_id.clone(), component_index, task_index)
            })
            .collect()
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

impl TaskDescription {
    fn to_definition(
        &self,
        component_id: ComponentId,
        component_index: usize,
        task_index: usize,
    ) -> TaskDefinition {
        TaskDefinition {
            id: self
                .id
                .clone()
                .unwrap_or_else(|| format!("component-{component_index}.task-{task_index}").into()),
            component_id,
            label: self
                .label
                .clone()
                .unwrap_or_else(|| "Unnamed Task".to_string()),
            description: self.description.clone().unwrap_or_default(),
        }
    }
}

impl MetricDescription {
    fn to_definition(
        &self,
        component_id: ComponentId,
        component_index: usize,
        metric_index: usize,
    ) -> MetricDefinition {
        MetricDefinition {
            id: self.id.clone().unwrap_or_else(|| {
                format!("component-{component_index}.metric-{metric_index}").into()
            }),
            component_id,
            label: self
                .label
                .clone()
                .unwrap_or_else(|| "Unnamed Metric".to_string()),
            description: self.description.clone().unwrap_or_default(),
            unit: self.unit.clone().unwrap_or_default(),
        }
    }
}

impl CutawayRegistryInner {
    fn metric_value_refs(
        &self,
        component_ids: &[ComponentId],
        metric_ids: &[MetricId],
    ) -> Vec<MetricValueRef> {
        self.components
            .iter()
            .enumerate()
            .flat_map(|(component_index, component)| {
                let component_id = component
                    .id
                    .clone()
                    .unwrap_or_else(|| format!("component-{component_index}").into());

                component
                    .metrics
                    .iter()
                    .enumerate()
                    .filter_map(move |(metric_index, metric)| {
                        let definition = metric.to_definition(
                            component_id.clone(),
                            component_index,
                            metric_index,
                        );

                        if !component_ids.is_empty()
                            && !component_ids
                                .iter()
                                .any(|id| id == &definition.component_id)
                        {
                            return None;
                        }

                        if !metric_ids.is_empty()
                            && !metric_ids.iter().any(|id| id == &definition.id)
                        {
                            return None;
                        }

                        Some(MetricValueRef {
                            metric_id: definition.id,
                            component_id: definition.component_id,
                            handle: metric.handle.clone(),
                        })
                    })
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use std::thread;
    use std::time::{Duration, Instant};

    use crate::MetricSnapshot;
    use crate::registry::CutawayRegistry;

    #[test]
    fn creates_inventory_from_registered_components() {
        let registry = CutawayRegistry::default();

        let latency = registry.register_component(|component| {
            component.set_id("api-gateway");
            component.set_name("API Gateway");
            component.set_status("healthy");
            component.set_description("Routes requests into the system.");
            component.add_tag("edge");
            component.set_level(0);
            let latency = component.register_metric(|metric| {
                metric.set_id("api-gateway.latency");
                metric.set_label("Latency");
                metric.set_description("Representative request latency.");
                metric.set_unit("ms");
            });
            component.set_configuration("runtime", "container");
            component.set_key_configuration("region", "eu-central-1");

            latency
        });

        registry.update_metrics().set(&latency, 18.0);

        let inventory = registry.component_inventory("local", true, true, true);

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
        let metrics = inventory.components[0].metrics.as_ref().unwrap();
        assert_eq!(metrics[0].id, "api-gateway.latency");
        assert_eq!(metrics[0].component_id, "api-gateway");
        assert_eq!(metrics[0].unit, "ms");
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
    fn creates_metric_snapshot_from_updated_handles() {
        let registry = CutawayRegistry::default();
        let latency = registry.register_component(|component| {
            component.set_id("api-gateway");
            component.set_name("API Gateway");

            component.register_metric(|metric| {
                metric.set_id("api-gateway.latency");
                metric.set_label("Latency");
                metric.set_description("Representative request latency.");
                metric.set_unit("ms");
            })
        });

        {
            let mut metrics = registry.update_metrics();
            metrics.set(&latency, 18.0);
        }

        let component_ids = ["api-gateway".into()];
        let snapshot = wait_for_metric_snapshot(&registry, &component_ids, &[], |snapshot| {
            snapshot.values.len() == 1
        });

        assert_eq!(snapshot.values.len(), 1);
        assert_eq!(snapshot.values[0].component_id, "api-gateway");
        assert_eq!(snapshot.values[0].metric_id, "api-gateway.latency");
        assert_eq!(snapshot.values[0].value, 18.0);
        assert!(snapshot.values[0].updated_at > 0);
    }

    #[test]
    fn creates_inventory_from_registered_tasks() {
        let registry = CutawayRegistry::default();

        let task = registry.register_component(|component| {
            component.set_id("api-gateway");
            component.set_name("API Gateway");

            component.register_task(|task| {
                task.set_id("api-gateway.http.request");
                task.set_label("HTTP request");
                task.set_description("Handles one inbound HTTP request.");
            })
        });

        let inventory = registry.component_inventory("local", true, true, true);
        let tasks = inventory.components[0].tasks.as_ref().unwrap();

        assert_eq!(tasks[0].id, "api-gateway.http.request");
        assert_eq!(tasks[0].component_id, "api-gateway");
        assert_eq!(tasks[0].label, "HTTP request");

        let mut execution = task.begin_execution();
        execution.set_parameter("method", "GET");
        execution.set_result("http.status", "200");
        execution.finish_success();

        let executions = registry.task_execution_snapshot(&["api-gateway".into()], &[], None, None);

        assert_eq!(executions.executions.len(), 1);
        assert_eq!(executions.executions[0].task_id, "api-gateway.http.request");
        assert_eq!(
            executions.executions[0].outcome,
            Some(crate::TaskExecutionOutcome::Success)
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

        let inventory = registry.component_inventory("local", true, true, true);

        assert_eq!(inventory.dependencies[0].from, "api-gateway");
        assert_eq!(inventory.dependencies[0].to, "component-catalog");
        assert_eq!(inventory.dependencies[0].label.as_deref(), Some("queries"));
    }

    fn wait_for_metric_snapshot(
        registry: &CutawayRegistry,
        component_ids: &[crate::ComponentId],
        metric_ids: &[crate::MetricId],
        ready: impl Fn(&MetricSnapshot) -> bool,
    ) -> MetricSnapshot {
        let deadline = Instant::now() + Duration::from_secs(1);

        loop {
            let snapshot = registry.metric_snapshot(component_ids, metric_ids);

            if ready(&snapshot) {
                return snapshot;
            }

            assert!(
                Instant::now() < deadline,
                "metric worker did not apply updates before timeout"
            );

            thread::sleep(Duration::from_millis(1));
        }
    }
}
