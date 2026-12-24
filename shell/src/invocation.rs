//! Parse only the process boundary. Once an input source is chosen, all
//! remaining words belong to the script or command, including Weft options.
use anyhow::{Context, Result, bail, ensure};
use brush_core::{
    RcLoadBehavior,
    namedoptions::{self, ShellOptionKind},
};
use std::{collections::BTreeMap, path::PathBuf};

pub struct Invocation {
    pub session: crate::startup::SessionOptions,
    pub rc: RcLoadBehavior,
    pub login: bool,
    pub noprofile: bool,
    pub force_interactive: bool,
    pub command: Option<String>,
    pub script: Option<String>,
    pub args: Vec<String>,
    pub options: BTreeMap<String, bool>,
}

fn usage() {
    println!("weft [--clean] [--offline] [--editor FILE] [--debug NEW_FILE]");
    #[cfg(feature = "ai")]
    println!("     [--config FILE] [--allow-cloud] [--trace NEW_FILE]");
    println!("     [--norc | --bashrc | --rcfile FILE | --init-file FILE] [--noprofile]
     [-il] [-eufnxvCahmBHb] [-o OPTION] [-c COMMAND [NAME [ARG...]] | -s [--] [ARG...] | SCRIPT [ARG...]]
     --clean skips default profiles and interactive rc files.
     --debug writes control metadata. Use --version to print the version.");
    #[cfg(feature = "ai")]
    println!("     --offline disables inference. --allow-cloud permits configured HTTPS providers for explicit text only.
     --trace writes sensitive model requests and replies.");
    #[cfg(not(feature = "ai"))]
    println!("     Standalone build. Inference is disabled and --offline is optional.");
}

impl Invocation {
    pub fn parse(mut words: impl Iterator<Item = String>) -> Result<Option<Self>> {
        let mut flags = Self {
            session: Default::default(),
            rc: RcLoadBehavior::Skip,
            // An explicit +l later in the argument list may override argv[0].
            login: std::env::args_os()
                .next()
                .is_some_and(|name| name.as_encoded_bytes().starts_with(b"-")),
            noprofile: false,
            force_interactive: false,
            command: None,
            script: None,
            args: Vec::new(),
            options: BTreeMap::new(),
        };
        let mut stdin = false;
        let mut command = false;
        let mut words = words.by_ref().peekable();
        while let Some(arg) = words.peek() {
            if !arg.starts_with(['-', '+']) || arg == "+" {
                break;
            }
            let arg = words.next().context("expected a shell option")?;
            match arg.as_str() {
                "--help" => {
                    usage();
                    return Ok(None);
                }
                "--version" => {
                    println!("weft {}", env!("CARGO_PKG_VERSION"));
                    return Ok(None);
                }
                "--allow-cloud" => flags.session.allow_cloud = true,
                "--offline" => flags.session.offline = true,
                "--clean" => {
                    flags.session.clean = true;
                    flags.rc = RcLoadBehavior::Skip;
                }
                "--trace" => {
                    flags.session.trace =
                        Some(words.next().context("missing trace filename")?.into())
                }
                "--debug" => {
                    flags.session.debug =
                        Some(words.next().context("missing debug filename")?.into())
                }
                "--editor" => {
                    flags.session.editor_config =
                        Some(words.next().context("missing editor profile")?.into())
                }
                "--config" => {
                    flags.session.config =
                        Some(words.next().context("missing configuration file")?.into())
                }
                "--norc" => flags.rc = RcLoadBehavior::Skip,
                "--noprofile" => flags.noprofile = true,
                "--login" => flags.login = true,
                "--bashrc" => {
                    flags.rc = RcLoadBehavior::LoadCustom(
                        PathBuf::from(std::env::var_os("HOME").context("HOME is unset")?)
                            .join(".bashrc"),
                    )
                }
                "--rcfile" | "--init-file" => {
                    flags.rc =
                        RcLoadBehavior::LoadCustom(words.next().context("missing rc file")?.into())
                }
                "--" | "-" => break,
                _ if arg.starts_with("--") => bail!("unsupported option {arg}"),
                _ => {
                    let enable = arg.starts_with('-');
                    for flag in arg[1..].chars() {
                        let name = match flag {
                            'i' => {
                                flags.force_interactive = enable;
                                continue;
                            }
                            'l' => {
                                flags.login = enable;
                                continue;
                            }
                            'c' if enable => {
                                command = true;
                                continue;
                            }
                            's' if enable => {
                                stdin = true;
                                continue;
                            }
                            'h' => "hashall",
                            'm' => "monitor",
                            'B' => "braceexpand",
                            'H' => "histexpand",
                            'b' => "notify",
                            'e' => "errexit",
                            'u' => "nounset",
                            'f' => "noglob",
                            'n' => "noexec",
                            'x' => "xtrace",
                            'v' => "verbose",
                            'C' => "noclobber",
                            'a' => "allexport",
                            'o' => {
                                let value = words.next().context("expected -o OPTION")?;
                                flags.set_option(&value, enable)?;
                                continue;
                            }
                            _ => bail!("unsupported option {flag}"),
                        };
                        flags.set_option(name, enable)?;
                    }
                    if command {
                        break;
                    }
                }
            }
        }
        if command {
            ensure!(!stdin, "choose -s or -c");
            flags.command = Some(words.next().context("missing command")?);
        } else if !stdin {
            flags.script = words.next();
        }
        flags.args = words.collect();
        Ok(Some(flags))
    }

    fn set_option(&mut self, name: &str, enable: bool) -> Result<()> {
        // Brush ignores unknown initial options. Reject a typo before any
        // user startup file or command runs (particularly -o pipefail).
        ensure!(
            namedoptions::options(ShellOptionKind::SetO)
                .get(name)
                .is_some(),
            "unknown shell option {name}"
        );
        self.options.insert(name.to_owned(), enable);
        Ok(())
    }
}
