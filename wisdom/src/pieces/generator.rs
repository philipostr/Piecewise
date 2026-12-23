use std::rc::Rc;

use serde::Deserialize;

use crate::{*, pieces::*};

#[derive(Clone, Debug, Deserialize)]
pub struct YamlGenerator {
    id: String,
    data: GeneratorData,
    #[serde(default)]
    states: Vec<State>,
    #[serde(default)]
    events: Vec<Event>,
    base: Box<YamlPieces>
}

impl YamlGenerator {
    pub fn resolve<'game>(self, inherited_states: Option<Rc<States>>) -> Result<Generator, GameReadError> {
        let mut states = match inherited_states {
            Some(states) => States::new(self.states).with_inherited(states),
            None => States::new(self.states),
        };

        if let Some(idx) = &self.data.index {
            states.push_own_state(State::new(idx));
        }
        if let Some(it) = &self.data.iterator {
            states.push_own_state(State::new(it));
        }

        let states = Rc::new(states);
        Ok(Generator {
            id: self.id,
            data: self.data,
            states: states.clone(),
            events: self.events,
            base: Box::new(self.base.resolve(Some(states.clone()))?),
        })
    }
}

#[derive(Debug)]
pub struct Generator {
    id: String,
    data: GeneratorData,
    states: Rc<States>,
    events: Vec<Event>,
    base: Box<Pieces>
}

impl Piece for Generator {
    type Data = GeneratorData;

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
        format!("Generator${id}")
    }

    fn piece_name(&self) -> String {
        "Generator".to_string()
    }

    fn html_tag(&self) -> String {
        "div".to_string()
    }

    fn extra_slf_props(&self) -> Result<Option<String>, GameBuildError> {
        let load_child = indent_by(8, format!("this.base_unloads.push({});", self.base.js_load_call()?));
        let set_it = indent_by(8, if let Some(it) = &self.data.iterator {
            format!("slf.states.{it} = State.create_inert(it);")
        } else {
            "".to_string()
        });
        let set_idx = indent_by(8, if let Some(idx) = &self.data.index {
            format!("slf.states.{idx} = State.create_inert(idx);")
        } else {
            "".to_string()
        });

        Ok(Some(indoc::formatdoc! {r#"
            base_unloads: [],
            bases_unload: function() {{
                this.base_unloads.forEach((u) => {{
                    u();
                }});
                this.base_unloads.length = 0;
            }},
            update: function(list) {{
                this.bases_unload();
                slf.element.innerHTML = "";

                list.forEach((it, idx) => {{
                    let slf = {{
                        ...this,
                        states: Object.create(this.states),
                    }};

                    {set_it}
                    {set_idx}

                    // Base
                    {load_child}
                }});
            }}
        "#}.trim_end().to_string()))
    }

    fn pre_ramble(&self) -> Option<String> {
        Some("slf.unloads.push(() => slf.bases_unload());".to_string())
    }

    fn children(&self) -> Option<&[Pieces]> {
        Some(std::slice::from_ref(&self.base))
    }
}

#[derive(Clone, Debug, Deserialize)]
pub struct GeneratorData {
    /// Not used to set a variable directly in JS, so does not need to be
    /// registered in `PieceData::plain_data()`.
    index: Option<String>,
    /// Not used to set a variable directly in JS, so does not need to be
    /// registered in `PieceData::plain_data()`.
    iterator: Option<String>,
    list: BindingWithDeps,
}

impl PieceData for GeneratorData {
    fn binding_data(&self) -> Vec<(&str, &BindingWithDeps, DataSetMethod)> {
        let mut bindings = Vec::new();

        bindings.push(("list", &self.list, DataSetMethod::Function("slf.update".to_string())));

        bindings
    }
}
