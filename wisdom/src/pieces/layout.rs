use serde::Deserialize;

use crate::{*, pieces::*};

#[derive(Clone, Debug, Deserialize)]
pub struct YamlLayout {
    id: String,
    #[serde(default)]
    data: LayoutData,
    #[serde(default)]
    states: Vec<State>,
    #[serde(default)]
    events: Vec<Event>,
    #[serde(default)]
    pieces: Vec<YamlPieces>
}

impl YamlLayout {
    pub fn resolve(self, inherited_states: Option<Rc<States>>) -> Result<Layout, GameReadError> {
        let states = Rc::new(match inherited_states {
            Some(states) => States::new(self.states).with_inherited(states),
            None => States::new(self.states),
        });

        Ok(Layout {
            id: self.id,
            data: self.data,
            states: states.clone(),
            events: self.events,
            pieces: self.pieces
                .into_iter()
                .map(|p| p.resolve(Some(states.clone())))
                .collect::<Result<_, _>>()?
        })
    }
}

#[derive(Debug)]
pub struct Layout {
    id: String,
    data: LayoutData,
    states: Rc<States>,
    events: Vec<Event>,
    pieces: Vec<Pieces>
}

impl Piece for Layout {
    type Data = LayoutData;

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
        format!("Layout${id}")
    }

    fn piece_name(&self) -> String {
        "Layout".to_string()
    }

    fn html_tag(&self) -> String {
        "div".to_string()
    }

    fn js_load_children(&self) -> Result<Option<String>, GameBuildError> {
        let load_fns = self.pieces.iter()
            .map(|p| Ok(format!("slf.unloads.push({});", p.js_load_call()?)))
            .collect::<Result<Vec<_>, GameBuildError>>()?;

        Ok(Some(load_fns.join("\n")))
    }

    fn children(&self) -> Option<&[Pieces]> {
        Some(&self.pieces)
    }
}

#[derive(Clone, Copy, Debug, Default, Deserialize)]
#[serde(rename_all = "kebab-case")]
enum PlaceX {
    #[default]
    SpaceEvenly,
}

impl From<PlaceX> for String {
    fn from(value: PlaceX) -> Self {
        match value {
            PlaceX::SpaceEvenly => "space-evenly".to_string(),
        }
    }
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LayoutData {
    place_x: PlaceX,
}

impl PieceData for LayoutData {
    fn plain_data(&self) -> String {
        format!("slf.element.style.justifyContent = \"{}\";", String::from(self.place_x))
    }
}
