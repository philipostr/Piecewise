use serde::Deserialize;

use crate::{*, pieces::*};

#[derive(Clone, Debug, Deserialize)]
pub struct YamlText {
    id: String,
    #[serde(default)]
    data: TextData,
    #[serde(default)]
    states: Vec<State>,
    #[serde(default)]
    events: Vec<Event>,
}

impl YamlText {
    pub fn resolve(self, inherited_states: Option<Rc<States>>) -> Result<Text, GameReadError> {
        let states = Rc::new(match inherited_states {
            Some(states) => States::new(self.states).with_inherited(states),
            None => States::new(self.states),
        });

        Ok(Text {
            id: self.id,
            data: self.data,
            states,
            events: self.events,
        })
    }
}

#[derive(Debug)]
pub struct Text {
    id: String,
    data: TextData,
    states: Rc<States>,
    events: Vec<Event>,
}

impl Piece for Text {
    type Data = TextData;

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
        format!("Text${id}")
    }

    fn piece_name(&self) -> String {
        "Text".to_string()
    }

    fn html_tag(&self) -> String {
        "p".to_string()
    }
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct TextData {
    text: Option<BindingWithDeps>,
}

impl PieceData for TextData {
    fn binding_data(&self) -> Vec<(&str, &BindingWithDeps, DataSetMethod)> {
        let mut bindings = Vec::new();

        if let Some(text) = &self.text {
            bindings.push(("text", text, DataSetMethod::Variable("slf.element.innerHTML".to_string())));
        }

        bindings
    }
}
