use std::{
    io::Write,
    time::Duration,
};

use smithay::{
    backend::{
        allocator::Fourcc,
        renderer::{
            ExportMem, TextureMapping,
            damage::OutputDamageTracker,
            gles::{GlesRenderer, GlesTarget},
        },
        winit::{self, WinitEvent},
    },
    desktop::layer_map_for_output,
    output::{Mode, Output, PhysicalProperties, Subpixel},
    reexports::calloop::EventLoop,
    utils::{Buffer as BufferCoord, Rectangle, Size, Transform},
};

use crate::Smallvil;

pub fn init_winit(
    event_loop: &mut EventLoop<Smallvil>,
    state: &mut Smallvil,
) -> Result<(), Box<dyn std::error::Error>> {
    let (mut backend, winit) = winit::init()?;

    let mode = Mode {
        size: backend.window_size(),
        refresh: 60_000,
    };

    let output = Output::new(
        "winit".to_string(),
        PhysicalProperties {
            size: (0, 0).into(),
            subpixel: Subpixel::Unknown,
            make: "Smithay".into(),
            model: "Winit".into(),
            serial_number: "Unknown".into(),
        },
    );
    let _global = output.create_global::<Smallvil>(&state.display_handle);
    output.change_current_state(Some(mode), Some(Transform::Flipped180), None, Some((0, 0).into()));
    output.set_preferred(mode);

    state.space.map_output(&output, (0, 0));

    let mut damage_tracker = OutputDamageTracker::from_output(&output);

    event_loop.handle().insert_source(winit, move |event, _, state| {
        match event {
            WinitEvent::Resized { size, .. } => {
                output.change_current_state(
                    Some(Mode {
                        size,
                        refresh: 60_000,
                    }),
                    None,
                    None,
                    None,
                );
                // Размер output изменился — пересчитать раскладку панелей.
                layer_map_for_output(&output).arrange();
            }
            WinitEvent::Input(event) => state.process_input_event(event),
            WinitEvent::Redraw => {
                let size = backend.window_size();
                let damage = Rectangle::from_size(size);

                {
                    let (renderer, mut framebuffer) = backend.bind().unwrap();
                    let scale = output.current_scale().fractional_scale();
                    let decor = crate::decorations::render_elements(state, scale.into());
                    smithay::desktop::space::render_output::<
                        _,
                        smithay::backend::renderer::element::solid::SolidColorRenderElement,
                        _,
                        _,
                    >(
                        &output,
                        renderer,
                        &mut framebuffer,
                        1.0,
                        0,
                        [&state.space],
                        &decor,
                        &mut damage_tracker,
                        [0.1, 0.1, 0.1, 1.0],
                    )
                    .unwrap();

                    // Alt+Tab открыт: снимаем кадр ДО того, как оболочка покажет оверлей.
                    if state.alttab_capture_pending {
                        state.alttab_capture_pending = false;
                        let counter = state.alttab_shot_counter;
                        state.alttab_shot_counter += 1;
                        let shot = capture_output_bmp(
                            renderer,
                            &framebuffer,
                            Size::<i32, BufferCoord>::from((size.w, size.h)),
                            counter,
                        );
                        state.alttab_set_shot(shot);
                    }
                }
                backend.submit(Some(&[damage])).unwrap();

                state.space.elements().for_each(|window| {
                    window.send_frame(
                        &output,
                        state.start_time.elapsed(),
                        Some(Duration::ZERO),
                        |_, _| Some(output.clone()),
                    )
                });

                for layer in layer_map_for_output(&output).layers() {
                    layer.send_frame(
                        &output,
                        state.start_time.elapsed(),
                        Some(Duration::ZERO),
                        |_, _| Some(output.clone()),
                    );
                }

                state.space.refresh();
                state.popups.cleanup();
                let _ = state.display_handle.flush_clients();

                // Ask for redraw to schedule new frame.
                backend.window().request_redraw();
            }
            WinitEvent::CloseRequested => {
                state.loop_signal.stop();
            }
            _ => (),
        };
    })?;

    Ok(())
}

/// Снимок уже отрисованного кадра в BMP для оверлея Alt+Tab.
///
/// Читаем прямо из framebuffer окна (не создаём offscreen): так не нужен
/// отдельный протокол screencopy. `map_texture` временно делает текущим
/// surfaceless-контекст, поэтому в конце восстанавливаем EGL-поверхность окна.
fn capture_output_bmp(
    renderer: &mut GlesRenderer,
    framebuffer: &GlesTarget<'_>,
    buf_size: Size<i32, BufferCoord>,
    counter: u64,
) -> Option<String> {
    let (flipped, pixels) = {
        let mapping = renderer
            .copy_framebuffer(
                framebuffer,
                Rectangle::from_size(buf_size),
                Fourcc::Argb8888,
            )
            .ok()?;
        let flipped = mapping.flipped();
        let data = renderer.map_texture(&mapping).ok()?;
        (flipped, data.to_vec())
    };

    let width = buf_size.w as u32;
    let height = buf_size.h as u32;
    let stride = width as usize * 4;
    let needed = stride * height as usize;
    if pixels.len() < needed {
        return None;
    }

    let path = std::env::temp_dir().join(format!("metro-de-alttab-{counter}.bmp"));
    let mut out = std::io::BufWriter::new(std::fs::File::create(&path).ok()?);
    let file_size = 54u32 + needed as u32;

    // BITMAPFILEHEADER
    out.write_all(b"BM").ok()?;
    out.write_all(&file_size.to_le_bytes()).ok()?;
    out.write_all(&0u32.to_le_bytes()).ok()?;
    out.write_all(&54u32.to_le_bytes()).ok()?;

    // BITMAPINFOHEADER, 32 бита на пиксель, BI_RGB
    out.write_all(&40u32.to_le_bytes()).ok()?;
    out.write_all(&(width as i32).to_le_bytes()).ok()?;
    // GlesMapping отдаёт строки снизу вверх; положительная высота = bottom-up BMP.
    out.write_all(&(if flipped { height as i32 } else { -(height as i32) }).to_le_bytes())
        .ok()?;
    out.write_all(&1u16.to_le_bytes()).ok()?;
    out.write_all(&32u16.to_le_bytes()).ok()?;
    out.write_all(&0u32.to_le_bytes()).ok()?;
    out.write_all(&(needed as u32).to_le_bytes()).ok()?;
    out.write_all(&2835i32.to_le_bytes()).ok()?;
    out.write_all(&2835i32.to_le_bytes()).ok()?;
    out.write_all(&0u32.to_le_bytes()).ok()?;
    out.write_all(&0u32.to_le_bytes()).ok()?;
    out.write_all(&pixels[..needed]).ok()?;
    out.flush().ok()?;

    // `map_texture` снял привязку surfaces — вернуть её, иначе eglSwapBuffers упадёт.
    let _ = renderer.copy_framebuffer(
        framebuffer,
        Rectangle::from_size(Size::from((1, 1))),
        Fourcc::Argb8888,
    );

    Some(path.to_string_lossy().into_owned())
}
