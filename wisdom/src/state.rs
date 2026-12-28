use std::rc::Rc;

use serde::Deserialize;

use crate::{Binding, BindingWithDeps, Callback, CallbackWithParams, DataSetMethod, GameReadError, js_inits};

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct State {
    id: String,
    data: StateData
}

impl State {
    pub fn new(id: &str) -> Self {
        Self {
            id: id.to_string(),
            data: StateData::default(),
        }
    }

    pub fn id(&self) -> String {
        self.id.clone()
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawStateData {
    value: BindingWithDeps,
    initialValue: Option<Binding>,
    validate: Option<Callback>,
}

impl From<RawStateData> for StateData {
    fn from(value: RawStateData) -> Self {
        let validate = if let Some(validate) = value.validate {
            Some(validate.with_params(&vec!["newState".to_string()]))
        } else {
            None
        };

        Self {
            value: value.value,
            initialValue: value.initialValue,
            validate,
        }
    }
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(from = "RawStateData")]
pub struct StateData {
    value: BindingWithDeps,
    initialValue: Option<Binding>,
    validate: Option<CallbackWithParams>,
}

impl StateData {
    fn as_json_pairs(&self, state_id: &str) -> String {
        let mut result = Vec::new();

        if let Some(validate) = &self.validate {
            let params = validate.params().join(", ");
            result.push(format!("validate: ({params}) => validate_{state_id}({{...inherited_state_snapshots(), ...state_snapshots()}}, {params})"));
        }

        result.join(",\n")
    }
}

#[derive(Debug, Default)]
pub struct States {
    own_states: Vec<State>,
    inherited_states: Option<Rc<States>>,
}

impl States {
    pub fn new(states: Vec<State>) -> Self {
        Self {
            own_states: states,
            inherited_states: None,
        }
    }

    pub fn with_inherited(mut self, inherited: Rc<Self>) -> Self {
        self.inherited_states = Some(inherited);
        self
    }

    pub fn push_own_state(&mut self, new_state: State) {
        self.own_states.push(new_state);
    }

    pub fn own_states(&self) -> &[State] {
        &self.own_states
    }

    pub fn all_state_names(&self) -> Vec<String> {
        self.own_states
            .iter()
            .map(|s| s.id.clone())
            .chain(self.inherited_states
                .clone()
                .map(|s| s.all_state_names())
                .unwrap_or_default()
            )
            .collect()
    }

    pub fn own_state_names(&self) -> Vec<String> {
        self.own_states
            .iter()
            .map(|s| s.id.clone())
            .collect()
    }

    pub fn inherited_state_names(&self) -> Vec<String> {
        self.inherited_states
            .clone()
            .map(|s| s.all_state_names())
            .unwrap_or_default()
    }

    pub fn js_register(&self, piece_id: &str) -> Result<String, GameReadError> {
        let bindings = self.own_states
            .iter()
            .map(|s| {
                let id = s.id();
                let data_obj = s.data.as_json_pairs(&format!("{id}${piece_id}"));
                (
                    s.id.as_str(),
                    &s.data.value,
                    DataSetMethod::Custom(Box::new(move |value| {
                        indoc::formatdoc! {r#"
                            slf.states.{id} = State.create({value}, {{
                                {data_obj}
                            }})
                        "#}.trim_end().to_string()
                    }))
                )
            })
            .collect::<Vec<_>>();

        js_inits(
            &bindings,
            piece_id,
            "state"
        )
    }

    pub fn js_set_funcs(&self, piece_id: &str) -> String {
        self.own_states
            .iter()
            .map(|s| {
                let name = &s.id;
                let initial_value = if let Some(initial_value) = &s.data.initialValue {
                    let source = initial_value.source();
                    indoc::formatdoc! {r#"
                        if ($.{name} === undefined) {{
                            $.{name} = () => {{
                                {source}
                            }}();
                        }}
                    "#}.trim_end().to_string()
                } else {
                    "".to_string()
                };
                let source = s.data.value.source();
                indoc::formatdoc! {"
                    function state_{name}${piece_id}($) {{
                        {initial_value}
                        {source}
                    }}
                "}.trim_end().to_string()
            })
            .collect::<Vec<_>>()
            .join("\n\n")
    }

    pub fn js_validate_funcs(&self, piece_id: &str) -> String {
        self.own_states
            .iter()
            .filter_map(|s| {
                if let Some(validate) = &s.data.validate {
                    let name = &s.id;
                    let source = validate.source();
                    let params = validate.params().join(", ");
                    Some(indoc::formatdoc! {"
                        function validate_{name}${piece_id}($, {params}) {{
                            {source}
                        }}
                    "}.trim_end().to_string())
                } else {
                    None
                }
            })
            .collect::<Vec<_>>()
            .join("\n\n")
    }
}
