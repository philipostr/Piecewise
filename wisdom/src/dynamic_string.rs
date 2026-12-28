use indent::indent_by;
use serde::Deserialize;

use crate::DataSetMethod;

#[derive(Clone, Debug, Deserialize)]
pub struct Callback {
    source: String,
}

impl Callback {
    pub fn source(&self) -> &str {
        &self.source
    }

    pub fn with_params(self, params: &[String]) -> CallbackWithParams {
        CallbackWithParams { source: self.source, params: params.to_vec() }
    }
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct CallbackWithParams {
    source: String,
    params: Vec<String>,
}

impl CallbackWithParams {
    pub fn source(&self) -> &str {
        &self.source
    }

    pub fn params(&self) -> &[String] {
        &self.params
    }
}

#[derive(Clone, Debug, Deserialize)]
pub struct Binding {
    source: String,
}

impl Binding {
    pub fn source(&self) -> &str {
        &self.source
    }

    pub fn with_deps(self, deps: &[String]) -> BindingWithDeps {
        BindingWithDeps { source: self.source, deps: deps.to_vec() }
    }
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct BindingWithDeps {
    source: String,
    deps: Vec<String>
}

impl BindingWithDeps {
    pub fn source(&self) -> &str {
        &self.source
    }

    pub fn deps(&self) -> &[String] {
        &self.deps
    }

    pub fn js_register_subs(
        &self,
        js_func_prefix: &str,
        name: &str, 
        piece_id: &str, 
        set_method: &DataSetMethod,
    ) -> String {
        self.deps
            .iter()
            .map(|s| {
                let set_data = indent_by(4, if js_func_prefix == "state" {
                    // Don't use `set_method`, which is used to initialize the state. Instead, use the state's
                    // mutate function directly.
                    indoc::formatdoc! {r#"
                        slf.states.{name}.mutate(state_{name}${piece_id}(
                            {{...inherited_state_snapshots(), ...state_snapshots()}}
                        ))
                    "#}.trim_end().to_string()
                } else {
                    set_method.js_set(indoc::formatdoc! {r#"
                        {js_func_prefix}_{name}${piece_id}(
                            {{...inherited_state_snapshots(), ...state_snapshots()}}
                        )
                    "#}.trim_end())
                });
                indoc::formatdoc! {r#"
                    (subscriptions.{s} ??= []).push(() => {{
                        {set_data}
                    }});
                "#}.trim_end().to_string()
            })
            .collect::<Vec<_>>()
            .join(";\n")
    }
}
