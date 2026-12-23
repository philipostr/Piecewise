use serde::Deserialize;

use crate::{*, pieces::*};

#[derive(Clone, Debug, Deserialize)]
pub struct YamlView {
    id: String,
    data: ViewData,
    #[serde(default)]
    states: Vec<State>,
    #[serde(default)]
    events: Vec<Event>,
    #[serde(default)]
    pieces: Vec<YamlPieces>
}

impl YamlView {
    pub fn resolve(self, inherited_states: Option<Rc<States>>) -> Result<View, GameReadError> {
        let states = Rc::new(match inherited_states {
            Some(states) => States::new(self.states).with_inherited(states),
            None => States::new(self.states),
        });

        Ok(View {
            id: self.id,
            data: self.data,
            states: states.clone(),
            events: self.events,
            pieces: self.pieces
                .into_iter()
                .map(|p| Ok(p.resolve(Some(states.clone()))?))
                .collect::<Result<Vec<_>, GameReadError>>()?
        })
    }
}

#[derive(Debug)]
pub struct View {
    id: String,
    data: ViewData,
    states: Rc<States>,
    events: Vec<Event>,
    pieces: Vec<Pieces>
}

impl Piece for View {
    type Data = ViewData;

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
        format!("View${id}")
    }

    fn piece_name(&self) -> String {
        "View".to_string()
    }

    fn html_tag(&self) -> String {
        "div".to_string()
    }

    fn extra_slf_props(&self) -> Result<Option<String>, GameBuildError> {
        let mut options_load = Vec::new();
        let options = self.pieces.iter()
            .map(|p| Ok::<_, GameBuildError>(format!("this.child_unloads.push({});", p.js_load_call()?)));

        for (i, load_call) in options.enumerate() {
            let load_call = load_call?;

            options_load.push(indoc::formatdoc! {r#"
                if (index == {i}) {{
                    {load_call}
                }}
            "#}.trim_end().to_string());
        }

        let options_load = indent_by(4, options_load.join("\n"));
        Ok(Some(indoc::formatdoc! {r#"
            curr_index: undefined,
            child_unloads: [],
            swapView: function(index) {{
                if (index == this.curr_index) {{
                    return;
                }}

                this.child_unloads.forEach((unload) => unload());
                this.child_unloads = [];
                this.element.innerHTML = "";

                this.curr_index = index;
                {options_load}
            }}
        "#}.trim_end().to_string()))
    }

    fn children(&self) -> Option<&[Pieces]> {
        Some(&self.pieces)
    }
}

#[derive(Clone, Debug, Deserialize)]
pub struct ViewData {
    index: BindingWithDeps
}

impl PieceData for ViewData {
    fn binding_data(&self) -> Vec<(&str, &BindingWithDeps, DataSetMethod)> {
        let mut bindings = Vec::new();

        bindings.push(("index", &self.index, DataSetMethod::Function("slf.swapView".to_string())));

        bindings
    }
}
