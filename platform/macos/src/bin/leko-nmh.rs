//! Native messaging host for Leko browser extensions: records extension heartbeats.

fn main() {
    leko_platform_macos::browser_host::run_process();
}
