use serde::Deserialize;

use crate::{*, pieces::*};

#[derive(Clone, Debug, Deserialize)]
pub struct YamlSection {
    id: String,
    #[serde(default)]
    data: SectionData,
    #[serde(default)]
    states: Vec<State>,
    #[serde(default)]
    events: Vec<Event>,
    #[serde(default)]
    pieces: Vec<YamlPieces>
}

impl YamlSection {
    pub fn resolve(self, inherited_states: Option<Rc<States>>) -> Result<Section, GameReadError> {
        let states = Rc::new(match inherited_states {
            Some(states) => States::new(self.states).with_inherited(states),
            None => States::new(self.states),
        });

        Ok(Section {
            id: self.id,
            data: self.data,
            states: states.clone(),
            events: self.events,
            pieces: self.pieces
                .into_iter()
                .map(|p| p.resolve(Some(states.clone())))
                .collect::<Result<Vec<_>, _>>()?
        })
    }
}

#[derive(Debug)]
pub struct Section {
    id: String,
    data: SectionData,
    states: Rc<States>,
    events: Vec<Event>,
    pieces: Vec<Pieces>
}

impl Piece for Section {
    type Data = SectionData;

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
        format!("Section${id}")
    }

    fn piece_name(&self) -> String {
        "Section".to_string()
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

#[derive(Clone, Debug, Default, Deserialize)]
pub struct SectionData {}

impl PieceData for SectionData {}
