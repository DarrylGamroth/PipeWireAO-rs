# PipeWireAO-rs

Rust bindings for the collision-free PipeWireAO and SPA libraries. This fork
adds ndarray formats, acquisition metadata, and owned filter helpers used by
the AO runtime. The published package identities are `pipewire-ao`,
`pipewire-ao-sys`, `libspa-ao`, and `libspa-ao-sys`; they do not replace the
upstream Rust packages.

The library targets retain the `pipewire`, `pipewire_sys`, `libspa`, and
`libspa_sys` source names so an existing consumer can select the AO package
explicitly without rewriting imports:

```toml
pipewire = { package = "pipewire-ao", version = "0.12" }
```

## Requirements

- Rust 1.100 or newer
- PipeWireAO development files providing `libpipewire-ao-5.0` and
  `libspa-ao-5.0` through pkg-config
- Clang (see [bindgen requirements](https://rust-lang.github.io/rust-bindgen/requirements.html))

[SDK CI](.github/workflows/sdk.yml) checks the AO fork against the Linux
SDK 5 archive and a private core. The inherited GitLab pipeline targets the
upstream distribution packages.

The build probes only the AO pkg-config names and intentionally fails when only
upstream PipeWire is installed. For an uninstalled sibling PipeWireAO build,
run Cargo through its Meson development environment.

## Registry and control on SDK 5

Use `pipewire::constants::{CLIENT_NODE_FACTORY, LINK_FACTORY, SPA_NODE_FACTORY}`
for factory lookup and `ObjectType` for interfaces. Typed binding negotiates the
lower of the advertised version and the SDK version. The core and proxy
`bound_properties` callbacks borrow the property dictionary for the duration
of the callback. Copy values you retain.

On nodes, ports and devices, `enum_params(seq, id, start, count, filter)`
takes an optional borrowed POD filter. Pass `None` for all matching records.
Use the returned `Result<i32, _>` to match parameter callbacks. The native
transport can replace `seq`. A separate core sync fences the end of the batch.

Handle the results of `subscribe_params`, `set_param` and `send_command`.
They report submission. Actual completion requires an event or a readback.
Node commands use `NodeCommand`. A device command takes a complete
`CommandDevice` POD including any properties and requires a v4 binding.

## Profiling and local module lifetime

Load `libpipewire-module-profiler` with `LocalModule::load` on the client
context before connecting. Keep the module alive while binding the
`ObjectType::Profiler` global as `pipewire::profiler::Profiler`. Use
`profiler.add_listener_local().profile(callback).register()?`. Each callback
borrows a SPA struct containing a batch of profiler objects. Copy any fields
you need after it returns. Drop the listener to detach the callback, then
drop the proxy to release the server subscription. The first subscription
starts native collection, so enable this explicitly when diagnosing a graph.

With `v1_1_0` or a later feature, `Stream::nsec()` reads the monotonic
clock used by stream time reports. A clock reading and a report timestamp
describe the age of the report. Capture timestamps have their own contract.

`LocalModule::on_free` installs a one-shot notification for native retirement.
The callback runs after the module's destroy hooks, with `is_loaded()` false.
Dropping a live owner disarms its notification and unloads the module.

## Independent buffer metadata

Native PipeWireAO 5.x owns the layouts in `spa/buffer/meta.h`. Cargo's
bindgen build regenerates sys bindings and inline helper wrappers from those
headers. The Rust 0.12 cohort requires native 5.x at build time. Retired
Acquisition, BufferProperties and AbsoluteTime metadata are unsupported.

`Buffer::metadata_records(requirements)` validates all bounded descriptors and
returns read-only `MetadataRecords` tied to the buffer lease. Typed accessors
return only valid facts. Iteration also exposes unavailable slots and opaque
optional bytes without allocating. Required descriptors use exact type and size;
unknown optional records remain skippable. Bounds are 64 records and 4096 aligned
bytes. `Parameters::with_metadata_record(type, size, required)` declares the cold
port capability without reducing custom IDs to a 32-bit mask.

Header publication counters remain distinct from physical acquisition identity.
ExposureTiming and ReferenceTimestamp use 24-byte native layouts; reference
timestamps preserve unsigned 64-bit nanoseconds. Optical chopping and electrical
trigger state remain independent. Clock labels alone do not establish
synchronization. No PTP provider is required.

Focused software verification uses `cargo test -p libspa-ao --lib` with the native
prefix's absolute `PKG_CONFIG_PATH` and `LD_LIBRARY_PATH`; this does not establish
physical clock accuracy or deadline performance.

## License
PipeWireAO-rs is distributed under the terms of the MIT license.

See [LICENSE](LICENSE) for more information.
