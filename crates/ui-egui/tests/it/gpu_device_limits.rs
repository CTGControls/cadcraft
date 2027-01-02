//! The wgpu device both apps create asks for the adapter's largest buffer (#2291): BEDIT's Edit
//! Block Definition preview of a whole architectural plan needed a 354 MB vertex buffer, over
//! wgpu's default 256 MiB cap, and the web canvas stayed black. Creates a real device through
//! the same setup hook the desktop and web apps use.
//!
//! On an adapter whose largest buffer is no more than wgpu's default, the device gets that much
//! with or without the hook, so nothing can be proved: the test then says that it skipped.

use std::io::Write;

use cadcraft_ui_egui::gpu;
use egui_wgpu::wgpu;

#[test]
fn the_device_gets_the_adapters_max_buffer_size() {
    let mut setup = egui_kittest::wgpu::default_wgpu_setup();
    gpu::request_adapter_limits(&mut setup);
    let rs = egui_kittest::wgpu::create_render_state(setup, Default::default());
    let adapter = rs.adapter.limits().max_buffer_size;
    let default = wgpu::Limits::default().max_buffer_size;
    if adapter <= default {
        // Not `eprintln!`: the test harness captures that and drops it when a test passes.
        writeln!(std::io::stderr(), "SKIPPED gpu_device_limits: the adapter's max_buffer_size ({adapter}) is not above wgpu's default ({default})")
            .ok();
        return;
    }
    assert_eq!(rs.device.limits().max_buffer_size, adapter, "the device is capped below what the adapter supports");
}
