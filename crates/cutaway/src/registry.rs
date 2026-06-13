use parking_lot::RwLock;
use std::sync::Arc;

#[derive(Clone, Default)]
pub struct CutawayRegistry {
    inner: Arc<CutawayRegistryInner>,
}

#[derive(Default)]
struct CutawayRegistryInner {
    components: RwLock<Vec<ComponentDescription>>,
}

#[derive(Default, Debug)]
pub struct ComponentDescription {
    name: Option<String>,
}

impl ComponentDescription {
    pub fn set_name(&mut self, name: impl Into<String>) {
        self.name = Some(name.into());
    }
}

impl CutawayRegistry {
    pub fn register_component(&self, f: impl FnOnce(&mut ComponentDescription)) {
        let mut component = ComponentDescription::default();
        f(&mut component);
        self.inner.components.write().push(component);
    }
}

#[cfg(test)]
mod tests {
    use crate::registry::CutawayRegistry;

    #[test]
    fn it_works() {
        let registry = CutawayRegistry::default();
        registry.register_component(|component| component.set_name("Testing"));
    }
}
