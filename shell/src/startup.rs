//! Resolve interactive settings once, after Brush startup. Script and piped
//! invocations never open editor profiles, history or diagnostic sinks.
#[cfg(feature = "ai")]
use crate::settings;
use crate::{editor, local, panel};
#[cfg(feature = "ai")]
use std::env;
use std::path::PathBuf;

#[derive(Default)]
pub(crate) struct SessionOptions {
    pub offline: bool,
    pub allow_cloud: bool,
    pub clean: bool,
    pub trace: Option<PathBuf>,
    pub debug: Option<PathBuf>,
    pub config: Option<PathBuf>,
    pub editor_config: Option<PathBuf>,
}

impl SessionOptions {
    pub fn editor(self) -> editor::Editor {
        let Self {
            config,
            editor_config,
            offline,
            allow_cloud,
            clean,
            debug,
            trace,
        } = self;
        let mut backend = editor::Editor::default();
        let explicit_editor = editor_config.is_some();
        let editor_path =
            editor_config.or_else(|| (!clean).then(|| local::xdg_config("editor.json")).flatten());
        if let Some(path) = editor_path
            && let Err(e) = backend.load(&path)
        {
            eprintln!(
                "weft: invalid editor settings ({}). Using defaults.",
                panel::safe(&e.to_string())
            );
        }
        if !clean && !explicit_editor {
            backend.allow_auto_history();
        }
        if let Some(path) = debug
            && let Err(err) = backend.diagnostics.open(&path)
        {
            eprintln!("weft: diagnostics disabled ({err}). Choose a new writable file.");
        }
        if let Some(path) = trace {
            match backend.diagnostics.open_trace(&path) {
                Ok(()) => eprintln!(
                    "weft: sensitive model tracing enabled · prompts, evidence and replies may contain secrets"
                ),
                Err(err) => {
                    eprintln!("weft: model trace disabled ({err}). Choose a new writable file.")
                }
            }
        }
        #[cfg(feature = "ai")]
        if offline {
            backend.disable("--offline");
        } else {
            let env_model =
                env::var_os("WEFT_MODEL").is_some() || env::var_os("WEFT_PORT").is_some();
            let config_path = config.or_else(|| {
                (!clean && !env_model)
                    .then(|| settings::default_path("providers.json"))
                    .flatten()
            });
            match settings::Profile::load(config_path.as_deref(), allow_cloud) {
                Ok(profile) => backend.configure(profile),
                Err(e) => {
                    eprintln!("weft: invalid model configuration ({e}). Inference disabled.");
                    backend.disable("invalid configuration")
                }
            }
        }
        #[cfg(not(feature = "ai"))]
        {
            let _ = (config, offline, allow_cloud);
            backend.disable("standalone build");
        }
        backend
    }
}
