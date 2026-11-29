from pathlib import Path
p = Path(r"C:\mfbuild\src\main.rs")
t = p.read_text(encoding="utf-8")
idx = t.rfind("}")
test = r'''
    /// Benchmark sintético: N segundos por la cadena DSP completa, sin mic/cable.
    /// Ejecutar: cargo test --release -- --ignored --nocapture dsp_throughput_benchmark
    #[test]
    #[ignore = "benchmark de throughput; ejecutar explicitamente"]
    fn dsp_throughput_benchmark() {
        use std::time::Instant;
        let settings = crate::config::Dsp::default();
        assert!(settings.enabled.iter().all(|v| *v), "bench requiere todas las etapas");
        assert!(settings.denoise_strength > 0.0, "bench requiere supresion activa");
        let params = std::sync::Arc::new(crate::dsp::Parameters::new(&settings));
        let mut processor = crate::dsp::Processor::new(settings);
        let seconds = 10usize;
        let frames = seconds * 100; // 10 ms a 48 kHz = 480 muestras
        let mut times = Vec::with_capacity(frames);
        let mut phase = 0.0f32;
        for frame in 0..frames {
            let start = Instant::now();
            for _ in 0..480 {
                phase += 0.017;
                let x = 0.18 * phase.sin() + 0.01 * (phase * 7.3).sin();
                processor.push(x, &params, |_| {});
            }
            if frame >= 20 {
                times.push(start.elapsed().as_secs_f64() * 1_000_000.0);
            }
        }
        times.sort_by(f64::total_cmp);
        let mean = times.iter().sum::<f64>() / times.len() as f64;
        let p99 = times[(times.len() as f64 * 0.99) as usize];
        let max = *times.last().unwrap();
        println!(
            "DSP_BENCH frames={} mean_us={:.1} p99_us={:.1} max_us={:.1} budget_pct_p99={:.1}",
            times.len(), mean, p99, max, p99 / 10_000.0 * 100.0
        );
    }
'''
t = t[:idx] + test + t[idx:]
p.write_text(t, encoding="utf-8")
print("bench ok")
