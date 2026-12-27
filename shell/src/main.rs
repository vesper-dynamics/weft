//! Process entry point. No provider or home configuration is required to run a
//! command. Non-terminal input never enters the collaborative editor.
#![forbid(unsafe_code)]
#[cfg(feature = "ai")]
mod assistant;
mod busy;
mod completion;
mod control;
mod devices;
mod diagnostics;
mod display;
mod editor;
#[cfg(feature = "ai")]
mod facts;
mod git;
mod hardware;
mod help;
mod indicator;
mod inquiry;
mod inspect;
#[cfg(feature = "ai")]
mod inventory;
mod invocation;
mod journal;
mod keyboard;
mod local;
#[cfg(feature = "ai")]
mod markdown;
mod measure;
mod overview;
mod packages;
mod panel;
mod peripherals;
mod pointer;
mod processes;
mod processor;
#[cfg(feature = "ai")]
mod progress;
#[cfg(feature = "ai")]
use bd_provider as provider;
#[cfg(all(test, feature = "ai"))]
mod replay;
mod research;
#[cfg(feature = "ai")]
use bd_provider::settings;
mod startup;
mod syntax;
mod task_ui;
mod terminal;
mod theme_ansi;
#[cfg(feature = "ai")]
use bd_provider::trace;

use anyhow::Result;
use brush_builtins::{BuiltinSet, ShellBuilderExt};
use brush_core::{ProfileLoadBehavior, RcLoadBehavior, Shell};
use brush_interactive::{InteractiveShell, MinimalInputBackend, ShellRef};
use std::{
    env,
    io::{self, IsTerminal},
    process::ExitCode,
};

#[tokio::main(worker_threads = 2)]
async fn main() -> ExitCode {
    match run(env::args().skip(1)).await {
        Ok(code) => code.into(),
        Err(err) => {
            eprintln!("weft: {err:#}");
            ExitCode::FAILURE
        }
    }
}

async fn run(arguments: impl Iterator<Item = String>) -> Result<u8> {
    let Some(invocation::Invocation {
        session,
        rc,
        login,
        noprofile,
        force_interactive,
        command,
        script,
        args,
        options,
    }) = invocation::Invocation::parse(arguments)?
    else {
        return Ok(0);
    };
    let mut args = args.into_iter();
    let tty = io::stdin().is_terminal() && io::stderr().is_terminal();
    let stdin = script.is_none() && command.is_none();
    let interactive = (stdin && tty) || force_interactive;
    let name = if command.is_some() {
        args.next()
    } else {
        script.clone()
    }
    .unwrap_or_else(|| {
        env::args()
            .next()
            .filter(|arg| arg.starts_with('-'))
            .unwrap_or_else(|| "weft".into())
    });
    let mut builder = Shell::builder().default_builtins(BuiltinSet::BashMode);
    for (name, enabled) in options {
        builder = if enabled {
            builder.enable_option(name)
        } else {
            builder.disable_option(name)
        };
    }
    if interactive {
        let prompt = if env::var_os("NO_COLOR").is_some() {
            r"\w ❯ "
        } else {
            r"\[\e[38;5;110m\]\w\[\e[0m\] \[\e[38;5;174m\]❯\[\e[0m\] "
        };
        builder = builder
            .var("PS1", brush_core::ShellVariable::new(prompt))
            .var("HISTFILE", brush_core::ShellVariable::new(String::new()));
    }
    let mut shell = builder
        .interactive(interactive)
        .command_string_mode(command.is_some())
        .read_commands_from_stdin(stdin)
        .shell_name(name)
        .shell_args(if script.is_none() {
            args.by_ref().collect()
        } else {
            Vec::new()
        })
        .login(login)
        .profile(if login && !noprofile {
            ProfileLoadBehavior::LoadDefault
        } else {
            ProfileLoadBehavior::Skip
        })
        .rc(if interactive {
            rc
        } else {
            RcLoadBehavior::Skip
        })
        .build()
        .await?;
    if let Some(command) = command {
        return Ok(shell.run_dash_c_command(command).await?.exit_code.into());
    }
    if let Some(path) = script {
        return Ok(shell.run_script(path, args).await?.exit_code.into());
    }
    let shell = ShellRef::new(tokio::sync::Mutex::new(shell));
    if tty {
        let mut backend = session.editor();
        // Dropping the interactive future releases the editor lease before
        // the runtime shuts down, including inside inline panels or a request.
        use rustix::process::Signal;
        use tokio::signal::unix::{SignalKind, signal};
        let mut term = signal(SignalKind::terminate())?;
        let mut hup = signal(SignalKind::hangup())?;
        let mut session = InteractiveShell::new(&shell, &mut backend, &Default::default())?;
        let shutdown = terminal::shutdown::Shutdown::new();
        // Pin outside select so cancellation cannot release the foreground
        // group before we check whether it belongs to a live child.
        let interactive = session.run_interactively();
        tokio::pin!(interactive);
        tokio::select! {
            result = &mut interactive => result?,
            _ = term.recv() => {
                shutdown.forward(Signal::TERM).await;
                return Ok(143);
            }
            _ = hup.recv() => {
                shutdown.forward(Signal::HUP).await;
                return Ok(129);
            }
        };
    } else {
        InteractiveShell::new(&shell, &mut MinimalInputBackend, &Default::default())?
            .run_interactively()
            .await?;
    }
    let status = shell.lock().await.last_exit_status();
    Ok(status)
}
