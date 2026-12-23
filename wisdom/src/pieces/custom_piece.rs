use std::{ffi::OsStr, fs, rc::Rc, sync::{LazyLock, Mutex, atomic::{AtomicBool, Ordering}}};
use serde::Deserialize;

use crate::{*, pieces::*};

static DEFINED_CUSTOM_PIECE_TYPES: LazyLock<Mutex<HashMap<&'static OsStr, &'static CustomPieceType>>> = LazyLock::new(|| Mutex::new(HashMap::new()));

pub fn init_custom_piece_types(dir: &str) -> Result<(), GameReadError> {
    for type_file in fs::read_dir(dir)? {
        let type_file = type_file?;
        let type_file_path = type_file.path();
        if !type_file_path.is_file() || type_file_path.extension() != Some(OsStr::new("yaml")) {
            continue;
        }

        let type_name = type_file_path
            .file_stem()
            .unwrap()
            .to_os_string()
            .leak();
        let custom_piece_type = Box::new(serde_saphyr::from_reader(
            std::fs::File::open(type_file_path)?
        )?);

        DEFINED_CUSTOM_PIECE_TYPES
            .lock()
            .map_err(|e| GameReadError::CustomPiece(
                format!("Could not save defined custom piece types: {e}")
            ))?
            .insert(type_name, Box::leak(custom_piece_type));
    }

    Ok(())
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
enum CustomPieceInput {
    Callback {
        id: String,
        #[serde(default)]
        required: bool,
        #[serde(default)]
        params: Vec<String>,
    },
    Bind {
        id: String,
        #[serde(default)]
        required: bool
    },
}

impl CustomPieceInput {
    fn required(&self) -> bool {
        match self {
            Self::Bind { required, .. } => *required,
            Self::Callback { required, .. } => *required,
        }
    }

    fn id(&self) -> &str {
        match self {
            Self::Bind { id, .. } => id,
            Self::Callback { id, .. } => id,
        }
    }
}

#[derive(Debug, Deserialize)]
struct CustomPieceType {
    inputs: Vec<CustomPieceInput>,
    base: YamlPieces,
    #[serde(skip)]
    base_was_built: AtomicBool,
}

#[derive(Debug, Deserialize)]
#[serde(untagged)]
pub enum CustomPieceArg {
    // Order is required. `Callback` is a subset of `BindingWithDeps`, so if it
    // is listed first, it will match a binding with `deps` defined, even though it
    // has no idea what `deps` is. `deny_unknown_fields` does not work as a fix.
    Binding(BindingWithDeps),
    Callback(Callback),
}

#[derive(Debug, Deserialize)]
pub struct RawYamlCustomPiece {
    id: String,
    r#type: String,
    inputs: HashMap<String, CustomPieceArg>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(try_from = "RawYamlCustomPiece")]
pub struct YamlCustomPiece {
    id: String,
    r#type: &'static CustomPieceType,
    type_name: String,
    data: CustomPieceData,
}

impl TryFrom<RawYamlCustomPiece> for YamlCustomPiece {
    type Error = GameReadError;

    fn try_from(value: RawYamlCustomPiece) -> Result<Self, Self::Error> {
        let r#type = DEFINED_CUSTOM_PIECE_TYPES
            .lock()
            .map_err(|e| GameReadError::CustomPiece(
                format!("Could not read defined custom piece types: {e}")
            ))?
            .get(&value.r#type.as_ref())
            .copied()
            .ok_or(GameReadError::CustomPiece(
                format!("Undefined custom piece type `{}`", value.r#type)
            ))?;

        let id = value.id;
        let mut og_inputs = value.inputs;

        let mut callback_data = Vec::new();
        let mut binding_data = Vec::new();

        // Collect all defined inputs, and make sure all required inputs are present
        for input in &r#type.inputs {
            let name = input.id();

            match og_inputs.remove(name) {
                Some(og_value) => match input {
                    CustomPieceInput::Callback {params, ..} => {
                        if let CustomPieceArg::Callback(callback) = og_value {
                            callback_data.push((name, callback.with_params(params)));
                        } else {
                            unreachable!();
                        }
                    },
                    CustomPieceInput::Bind {..} => {
                        if let CustomPieceArg::Binding(binding) = og_value {
                            binding_data.push((name, binding));
                        } else {
                            dbg!(og_value);
                            dbg!(name);
                            unreachable!();
                        }
                    },
                },
                None if input.required() => return Err(GameReadError::CustomPiece(
                    format!("Input `{}` required for custom piece type `{}` (piece '{id}')", input.id(), value.r#type)
                )),
                _ => continue
            };
        }

        // Raise an error if any extra undefined inputs are present
        if !og_inputs.is_empty() {
            let extras = og_inputs.into_keys()
                .map(|i| format!("'{i}'"))
                .collect::<Vec<_>>()
                .join(", ");

            return Err(GameReadError::CustomPiece(
                format!("Unknown inputs {{{extras}}} found for piece '{id}', remove them")
            ));
        }

        Ok(Self {
            id,
            r#type,
            type_name: value.r#type,
            data: CustomPieceData {
                callbacks: callback_data,
                bindings: binding_data,
            },
        })
    }
}

impl YamlCustomPiece {
    pub fn resolve(self, inherited_states: Option<Rc<States>>) -> Result<CustomPiece, GameReadError> {
        let states = match inherited_states {
            Some(states) => States::default().with_inherited(states),
            None => States::default(),
        };

        Ok(CustomPiece {
            id: self.id,
            base: Box::new(
                // Give the custom piece's inputs as inherited states to the base.
                // The base can then use them just like it would use regular states,
                // whether the state is actually subscribable or not (binding vs. callback).
                // The user must know.
                self.r#type.base.clone().resolve(Some(
                    Rc::new(States::new(
                        self.r#type.inputs
                            .iter()
                            .map(|input| State::new(input.id()))
                            .collect()
                    ))
                ))?
            ),
            type_name: self.type_name,
            states,
            data: self.data,
        })
    }
}

#[derive(Debug)]
pub struct CustomPiece {
    id: String,
    base: Box<Pieces>,
    type_name: String,
    states: States,
    data: CustomPieceData,
}

impl Piece for CustomPiece {
    type Data = CustomPieceData;

    fn states(&self) -> &States {
        &self.states
    }

    fn events(&self) -> &[Event] {
        &[]
    }

    fn data(&self) -> &Self::Data {
        &self.data
    }

    fn piece_id(&self) -> String {
        let id = &self.id;
        let custom_type = &self.type_name;
        format!("{custom_type}${id}")
    }

    fn piece_name(&self) -> String {
        String::new()
    }

    fn html_tag(&self) -> String {
        String::new()
    }

    fn html_skeleton(&self) -> String {
        self.base.html_skeleton()
    }

    fn js_load_fn(&self, writer: &mut std::io::BufWriter<std::fs::File>) -> Result<(), GameBuildError> {
        let types = DEFINED_CUSTOM_PIECE_TYPES.lock()
            .map_err(|e| GameBuildError::CustomType(format!("mutex was poisoned: {e}")))?;
        let this_type = types.get::<OsStr>(self.type_name.as_ref())
            .ok_or(GameBuildError::CustomType(format!(
                "type '{}' not found, after creating a piece of that type",
                self.type_name
            )))?;

        let piece_id = self.piece_id();
        let bind_funcs = self.data().js_bind_funcs(&piece_id);
        let callback_funcs = self.data().js_callback_funcs(&piece_id);
        let mut js_load_fn = indoc::formatdoc! {r#"
            {callback_funcs}

            {bind_funcs}
        "#}.trim_end().to_string();
        js_load_fn.push_str("\n\n");
        writer.write_all(js_load_fn.as_bytes())?;

        // Everything above is fine running once for every use of a custom type, because each use
        // results in different inputs, and each input requires its own function. However, because
        // the inputs are passed as `parent.states` to the base's load function, the latter is
        // entirely generic. Therefore, we must not create a second load function, as it will add
        // nothing but duplication bloat.
        if this_type.base_was_built.load(Ordering::Relaxed) {
            return Ok(());
        }
        this_type.base_was_built.store(true, Ordering::Relaxed);
        self.base.js_load_fn(writer)
    }

    fn js_load_call(&self) -> Result<String, GameBuildError> {
        let states = self.states.inherited_state_names();
        let piece_id = self.piece_id();

        let bind_input_inits = indent_by(4, self.data.bindings
            .iter()
            .map(|(name, _)| {
                indoc::formatdoc! {r#"
                    slf.states.{name} = State.create(
                        bind_{name}${piece_id}(inherited_state_snapshots()),
                        {{}}
                    );
                "#}.trim_end().to_string()
            })
            .collect::<Vec<_>>()
            .join("\n")
        );
        let callback_input_inits = indent_by(4, self.data.callbacks
            .iter()
            .map(|(name, callback)| {
                let params = callback.params().join(", ");
                indoc::formatdoc! {r#"
                    slf.states.{name} = State.create_inert(({params}) => callback_{name}${piece_id}(
                        {{ ...inherited_state_snapshots(), ...state_snapshots() }},
                        {params}
                    ));
                "#}.trim_end().to_string()
            })
            .collect::<Vec<_>>()
            .join("\n")
        );
        let input_subscriptions = indent_by(4, self.data.binding_data()
            .iter()
            .map(|(name, binding, set_method)| binding.js_register_subs(
                name, 
                &self.piece_id(), 
                set_method,
            ))
            .collect::<Vec<_>>()
            .join("\n"));

        let base_call = self.base.js_load_call()?;

        Ok(indoc::formatdoc! {r#"
            {{
                let slf = {{
                    ...slf_old,
                    states: Object.create(null),
                }};

                // Input initializations
                {bind_input_inits}
                {callback_input_inits}

                // Input subscriptions
                {input_subscriptions}

                slf.unloads.push({base_call});
            }}
        "#}.trim_end().to_string())
    }
}

/// Functionally equivalent to inputs, but implements `PieceData`
#[derive(Clone, Debug)]
pub struct CustomPieceData {
    callbacks: Vec<(&'static str, CallbackWithParams)>,
    bindings: Vec<(&'static str, BindingWithDeps)>,
}

impl PieceData for CustomPieceData {
    fn binding_data(&self) -> Vec<(&str, &BindingWithDeps, DataSetMethod)> {
        let mut bindings = Vec::new();

        for (name, binding) in &self.bindings {
            // Required to satisfy the borrow-checker with a 'static reference,
            // `*name` is, but it doesn't notice otherwise.
            let name = *name;

            bindings.push((name, binding, DataSetMethod::Custom(Box::new(move |value| {
                let value = indent_by(4, value);

                indoc::formatdoc! {r#"
                    slf.states.{name}.mutate(() => {{
                        {value}
                    }});
                "#}.trim_end().to_string()
            }))));
        }

        bindings
    }

    fn callback_data(&self) -> Vec<(&str, &CallbackWithParams, DataSetMethod)> {
        let mut callbacks = Vec::new();

        for (name, callback) in &self.callbacks {
            // Required to satisfy the borrow-checker with a 'static reference,
            // `*name` is, but it doesn't notice otherwise.
            callbacks.push((*name, callback, DataSetMethod::Variable(format!("slf.states.{name}"))));
        }

        callbacks
    }
}
