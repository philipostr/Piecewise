use std::rc::Rc;

use serde::Deserialize;

use crate::{*, pieces::*};

#[derive(Clone, Debug, Deserialize)]
pub struct YamlButton {
    id: String,
    #[serde(default)]
    data: ButtonData,
    #[serde(default)]
    states: Vec<State>,
    #[serde(default)]
    events: Vec<Event>,
}

impl YamlButton {
    pub fn resolve(self, inherited_states: Option<Rc<States>>) -> Result<Button, GameReadError> {
        let states = Rc::new(match inherited_states {
            Some(states) => States::new(self.states).with_inherited(states),
            None => States::new(self.states),
        });

        Ok(Button {
            id: self.id,
            data: self.data,
            states,
            events: self.events,
        })
    }
}

#[derive(Debug)]
pub struct Button {
    id: String,
    data: ButtonData,
    states: Rc<States>,
    events: Vec<Event>,
}

impl Piece for Button {
    type Data = ButtonData;

    fn states(&self) -> &States {
        &self.states
    }

    fn events(&self) -> &[Event] {
        &self.events
    }

    fn data(&self) -> &Self::Data {
        &self.data
    }

    fn piece_id(&self) -> String {
        let id = &self.id;
        format!("Button${id}")
    }

    fn piece_name(&self) -> String {
        "Button".to_string()
    }

    fn html_tag(&self) -> String {
        "button".to_string()
    }
}

#[derive(Deserialize)]
pub struct RawButtonData {
    text: Option<BindingWithDeps>,
    onclick: Option<Callback>,
}

impl From<RawButtonData> for ButtonData {
    fn from(value: RawButtonData) -> Self {
        Self {
            text: value.text,
            onclick: value.onclick.map(|c| c.with_params(&[]))
        }
    }
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(from = "RawButtonData")]
pub struct ButtonData {
    text: Option<BindingWithDeps>,
    onclick: Option<CallbackWithParams>,
}

impl PieceData for ButtonData {
    fn binding_data(&self) -> Vec<(&str, &BindingWithDeps, DataSetMethod)> {
        let mut bindings = Vec::new();

        if let Some(text) = &self.text {
            bindings.push(("text", text, DataSetMethod::Variable("slf.element.innerHTML".to_string())));
        }

        bindings
    }

    fn callback_data(&self) -> Vec<(&str, &CallbackWithParams, DataSetMethod)> {
        let mut callbacks = Vec::new();

        if let Some(onclick) = &self.onclick {
            callbacks.push(("onclick", onclick, DataSetMethod::Variable("slf.element.onclick".to_string())));
        }

        callbacks
    }
}
