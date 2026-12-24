# Weft on Linux x86_64

Unpack one archive into its own directory and run these commands there.

```sh
./weft --version
./weft --help
./weft --clean --offline
```

This starts a child shell without loading your usual Weft profiles or interactive rc file. Use `exit` to return to the parent shell. No installation or login-shell change is needed. To roll back, leave the new shell and start the previous executable.

- In direct Kwi, panels use graphics over your terminal text. If graphics are disabled or you prefer native text, start with `WEFT_OVERLAY=text ./weft`.
- Press **F1** for help, **F2** for the workspace, **Tab** for completion and **Ctrl+R** to search history. Enter in history recalls a command for review. Enter at the prompt runs it.
- Try `/help`, `/status` and `/editor`. Use `/editor persist on` only if you want Weft to write command history. A clean session can still inherit environment variables.
- The standalone binary omits model support. In the default build, `--offline` disables inference for the session. This setting leaves ordinary shell commands free to use the network.
- For model setup in the default build, start `./weft` and read `/help configure`. Review the destination and request contents before sending private information.

Weft embeds Brush. Bash compatibility is partial. Test important startup files and scripts in a disposable environment before relying on them.
