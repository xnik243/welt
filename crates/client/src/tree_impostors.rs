//! Ferne Bäume als Billboard-Impostor: ein senkrechtes, zur Kamera gedrehtes Viereck je Baum, Silhouette prozedural je Baumart
//! (shaders/impostor.wgsl), kalter Farb-Pass und Nebel wie das Modell. Übergang Modell ↔ Impostor per Raster-Dither (kein Popping).
//! Ein: Pflanzen-Instanz (32 B, welt_shared::flora::encode) + Modellhöhe/-radius. Aus: umgeschriebene Instanz, Pipeline, Zeichenaufruf.
//! Tuning: Schwelle/Überblendung je Stufe in `config::TIERS` (imp_dist, imp_fade); Silhouetten und Farben in impostor.wgsl.
//! Leistung: 2 Dreiecke je Baum statt ~100–600, ein Draw-Call für alle; wirft keinen Schatten.

/// Bäume sind die Modelle 0..20 (Laub, Kiefer, knorrig, tot je 5; welt_shared::flora::MODELS).
pub fn is_tree(m: usize) -> bool {
    m < 20
}

/// Instanz für den Impostor: Größe = [Kronenradius, Höhe, 1] in Metern statt Modell-Faktoren.
pub fn push(out: &mut Vec<u8>, rec: &[u8], model_h: f32, model_r: f32) {
    let f = |i: usize| f32::from_le_bytes([rec[i], rec[i + 1], rec[i + 2], rec[i + 3]]);
    out.extend_from_slice(&rec[..16]);
    out.extend_from_slice(&(model_r * f(16) * 0.8).to_le_bytes());
    out.extend_from_slice(&(model_h * f(20)).to_le_bytes());
    out.extend_from_slice(&1f32.to_le_bytes());
    out.extend_from_slice(&rec[28..32]);
}

/// Pipeline: nur der Instanzpuffer (Slot 0, Instanz-Schritt), Ecken aus vertex_index, deckend mit Alpha-Test.
pub fn pipeline(device: &wgpu::Device, module: &wgpu::ShaderModule, layout: &wgpu::PipelineLayout, fmt: wgpu::TextureFormat, depth: wgpu::DepthStencilState) -> wgpu::RenderPipeline {
    const ATTRS: [wgpu::VertexAttribute; 3] = wgpu::vertex_attr_array![5 => Float32x4, 6 => Float32x3, 7 => Uint32];
    let buffers = [wgpu::VertexBufferLayout { array_stride: 32, step_mode: wgpu::VertexStepMode::Instance, attributes: &ATTRS }];
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("impostor"),
        layout: Some(layout),
        vertex: wgpu::VertexState { module, entry_point: Some("vs_imp"), buffers: &buffers, compilation_options: Default::default() },
        fragment: Some(wgpu::FragmentState {
            module,
            entry_point: Some("fs_imp"),
            targets: &[Some(wgpu::ColorTargetState { format: fmt, blend: Some(wgpu::BlendState::REPLACE), write_mask: wgpu::ColorWrites::ALL })],
            compilation_options: Default::default(),
        }),
        primitive: Default::default(),
        depth_stencil: Some(depth),
        multisample: Default::default(),
        multiview: None,
        cache: None,
    })
}

/// Alle Impostor eines Bildes: Instanzen `range` im Pflanzen-Instanzpuffer. Rückgabe: Anzahl Draw-Calls.
pub fn draw(rp: &mut wgpu::RenderPass<'_>, pipe: &wgpu::RenderPipeline, inst: &wgpu::Buffer, range: (u32, u32)) -> u32 {
    if range.1 == 0 {
        return 0;
    }
    rp.set_pipeline(pipe);
    rp.set_vertex_buffer(0, inst.slice(..));
    rp.draw(0..6, range.0..range.0 + range.1);
    1
}

#[cfg(test)]
mod tests {
    #[test]
    fn umschreiben_behaelt_ort_und_modell() {
        let mut rec = Vec::new();
        for v in [1.0f32, 2.0, 3.0, 0.5, 2.0, 1.5, 2.0] {
            rec.extend(v.to_le_bytes());
        }
        rec.extend([7, 0, 99, 0]);
        let mut out = Vec::new();
        super::push(&mut out, &rec, 10.0, 3.0);
        assert_eq!(out.len(), 32);
        assert_eq!(&out[..16], &rec[..16]);
        assert_eq!(&out[28..], &rec[28..]);
        assert_eq!(f32::from_le_bytes(out[20..24].try_into().unwrap()), 15.0);
    }
}
