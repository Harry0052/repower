# Foundation options

- [Serde](https://github.com/serde-rs/serde/releases) (MIT OR Apache-2.0) is actively
  released; adopt when Rust handles broader structured inputs. The CLI here emits
  only allowlisted, compile-time or bounded verified fields.
- [Rust CSV](https://github.com/BurntSushi/rust-csv) (Unlicense OR MIT) is a mature
  general parser. The six-field generated reference file cannot contain quoted or
  free-text input, so both current readers intentionally reject general CSV shape.
- [Clap](https://github.com/clap-rs/clap/releases) (MIT OR Apache-2.0) is actively
  released and suitable as CLI args grow. There are presently just two record IDs.
- No download-time Rust dependencies were selected. Testing the browser library
  uses Node's built-in test runner. No runtime third-party JS bundles or services.
- OpenDSS, pandapower, OSM grid and IEEE feeder data were excluded rather than
  incorporated: physical models, location and network topology are outside scope.
