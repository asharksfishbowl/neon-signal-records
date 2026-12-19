//! Measure factory-instrument loudness and optionally write calibrated gains.
//!
//! ```bash
//! cargo run -p nsr-app --release --bin nsr-check-levels
//! cargo run -p nsr-app --release --bin nsr-check-levels -- --write
//! ./scripts/check-instrument-levels.sh --write
//! ```

use std::env;
use std::fs;
use std::path::PathBuf;
use std::process::ExitCode;

use nsr_audio::{
    generate_gains_rs, generate_gains_ts, measure_factory_bank, PEAK_CEILING_DB, TARGET_RMS_DB,
};
use nsr_core::InstrumentPreset;

fn main() -> ExitCode {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("warn")).init();

    let args: Vec<String> = env::args().skip(1).collect();
    let write = args.iter().any(|a| a == "--write" || a == "-w");
    let verify = args.iter().any(|a| a == "--verify" || a == "-v");
    let csv = args.iter().any(|a| a == "--csv");
    let target_rms_db = args
        .windows(2)
        .find(|w| w[0] == "--target-rms")
        .and_then(|w| w[1].parse().ok())
        .unwrap_or(TARGET_RMS_DB);
    let peak_ceiling_db = args
        .windows(2)
        .find(|w| w[0] == "--peak-ceiling" || w[0] == "--target-db")
        .and_then(|w| w[1].parse().ok())
        // Single-note probes stay near −12 dBFS so chords and a full band
        // keep headroom above the master knee.
        .unwrap_or(PEAK_CEILING_DB);
    let sample_rate = 22_050.0f32;
    // Default: calibrate from a fixed probe gain. `--verify --write` refines
    // from each preset's *current* gain (handles soft-knee nonlinearity).
    let calibrate = !verify;

    println!(
        "Measuring {} factory instruments @ {sample_rate} Hz (target RMS {target_rms_db:.1} dBFS, peak ceiling {peak_ceiling_db:.1} dBFS, {})…",
        InstrumentPreset::factory_bank().len(),
        if calibrate {
            "calibration gain 0.50"
        } else {
            "current gains → verify"
        }
    );

    let levels = measure_factory_bank(sample_rate, target_rms_db, peak_ceiling_db, calibrate);
    let mut clipped = 0usize;
    let mut silent = 0usize;
    let mut hot = 0usize;
    let mut quiet = 0usize;

    if csv {
        println!("name,category,kind,sf,drum,gain,peak_db,rms_db,suggested,clipped,silent");
    } else {
        println!(
            "{:<28} {:>7} {:>8} {:>8} {:>8}  {}",
            "Instrument", "gain", "peak dB", "rms dB", "suggest", "flags"
        );
        println!("{}", "-".repeat(78));
    }

    for level in &levels {
        let mut flags = Vec::new();
        if level.clipped {
            clipped += 1;
            flags.push("CLIP");
        }
        if level.silent {
            silent += 1;
            flags.push("SILENT");
        }
        if !level.silent && level.peak_db > peak_ceiling_db + 0.5 {
            hot += 1;
            flags.push("HOT");
        }
        if !level.silent && level.rms_db < target_rms_db - 6.0 {
            quiet += 1;
            flags.push("QUIET");
        }
        if csv {
            println!(
                "{},{},{:?},{},{},{:.4},{:.2},{:.2},{:.4},{},{}",
                level.name.replace(',', ";"),
                level.category.replace(',', ";"),
                level.kind,
                level.sf_program,
                level.drum_program,
                level.current_gain,
                level.peak_db,
                level.rms_db,
                level.suggested_gain,
                level.clipped,
                level.silent
            );
        } else {
            println!(
                "{:<28} {:>7.3} {:>8.1} {:>8.1} {:>8.3}  {}",
                trunc(&level.name, 28),
                level.current_gain,
                level.peak_db,
                level.rms_db,
                level.suggested_gain,
                flags.join(",")
            );
        }
    }

    let audible: Vec<_> = levels.iter().filter(|l| !l.silent).collect();
    let avg_peak = if audible.is_empty() {
        -90.0
    } else {
        audible.iter().map(|l| l.peak_db).sum::<f32>() / audible.len() as f32
    };
    let max_peak = audible
        .iter()
        .map(|l| l.peak_db)
        .fold(-90.0f32, f32::max);
    let min_peak = audible
        .iter()
        .map(|l| l.peak_db)
        .fold(0.0f32, f32::min);

    println!();
    println!(
        "Summary: {} instruments · {} audible · avg peak {avg_peak:.1} dB · range {min_peak:.1}…{max_peak:.1} dB",
        levels.len(),
        audible.len()
    );
    println!(
        "  clipped={clipped}  hot(peak>{:.0})={hot}  quiet(rms<{:.0})={quiet}  silent={silent}",
        peak_ceiling_db + 0.5,
        target_rms_db - 6.0
    );

    if write {
        let core_path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../nsr-core/src/instrument_gains.rs");
        let core_path = core_path.canonicalize().unwrap_or(core_path);
        let rs = generate_gains_rs(&levels);
        if let Err(e) = fs::write(&core_path, &rs) {
            eprintln!("failed to write {}: {e}", core_path.display());
            return ExitCode::FAILURE;
        }
        println!("Wrote calibrated gains → {}", core_path.display());

        let ts_path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../mobile/src/audio/instrumentGains.ts");
        let ts_path = ts_path.canonicalize().unwrap_or(ts_path);
        let ts = generate_gains_ts(&levels);
        if let Err(e) = fs::write(&ts_path, ts) {
            eprintln!("failed to write {}: {e}", ts_path.display());
            return ExitCode::FAILURE;
        }
        println!("Wrote mobile gains → {}", ts_path.display());
    } else {
        println!("Tip: re-run with --write to update instrument_gains.rs + mobile instrumentGains.ts");
    }

    // Fail CI-style if anything hard-clips at measure gain 1.0 *after* suggestions
    // would still clip (suggested already clamped). Soft warning only here.
    if clipped > 0 {
        eprintln!("warning: {clipped} instrument(s) clipped during probe (will be gain-reduced)");
    }
    if silent > levels.len() / 2 {
        eprintln!("error: majority of instruments silent — is FluidR3_GM.sf2 available?");
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}

fn trunc(s: &str, n: usize) -> String {
    if s.chars().count() <= n {
        s.to_string()
    } else {
        let mut t: String = s.chars().take(n.saturating_sub(1)).collect();
        t.push('…');
        t
    }
}
