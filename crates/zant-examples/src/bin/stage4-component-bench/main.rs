mod run;
mod scene;
use scene::*;
use serde_json::{Value, json};
use std::{
    env, fs,
    path::PathBuf,
    process::Command,
    time::{SystemTime, UNIX_EPOCH},
};

const CASES: [&str; 9] = [
    "light_neutral_single",
    "dark_neutral_single",
    "light_photo_backdrop",
    "dark_photo_backdrop",
    "dense_text_backdrop",
    "multi_control_screen",
    "rapid_click_burst",
    "midflight_interrupt_drag",
    "oob_drag_resize_blur",
];

fn metrics(frames: &[f64]) -> Value {
    let mut ordered = frames.to_vec();
    ordered.sort_by(f64::total_cmp);
    let n = ordered.len();
    let avg = ordered.iter().sum::<f64>() / n as f64;
    let raw = 1000. / avg;
    json!({
        "steady_frames": n,
        "steady_avg_ms": avg,
        "steady_p95_ms": ordered[(95*n).div_ceil(100)-1],
        "steady_max_ms": ordered[n-1],
        "raw_fps": raw,
        "effective_fps": raw.min(60.),
        "slow_frames_ge_16_7ms": ordered.iter().filter(|&&x|x>=16.7).count()
    })
}
fn command(program: &str, args: &[&str]) -> Option<String> {
    let result = Command::new(program).args(args).output().ok()?;
    result
        .status
        .success()
        .then(|| String::from_utf8_lossy(&result.stdout).trim().to_owned())
}
fn cpu() -> String {
    env::var("PROCESSOR_IDENTIFIER")
        .ok()
        .or_else(|| command("sysctl", &["-n", "machdep.cpu.brand_string"]))
        .or_else(|| {
            let hardware = command("system_profiler", &["SPHardwareDataType"])?;
            hardware.lines().map(str::trim).find_map(|line| {
                line.strip_prefix("Chip: ")
                    .or_else(|| line.strip_prefix("Processor Name: "))
                    .map(str::to_owned)
            })
        })
        .unwrap_or_else(|| env::consts::ARCH.to_owned())
}

fn main() {
    let mut args = env::args_os().skip(1);
    let dir = if let Some(arg) = args.next() {
        assert_eq!(arg, "--out-dir");
        PathBuf::from(args.next().expect("output directory"))
    } else {
        PathBuf::from("target/stage4-report/mac")
    };
    assert!(args.next().is_none());
    fs::create_dir_all(dir.join("shots")).unwrap();
    let mut rows = vec![];
    let mut summary = json!({});
    let mut all = vec![];
    for kind in ALL {
        let mut frames = vec![];
        let mut cold = vec![];
        let mut idle = 0;
        let mut passes = 0;
        for scenario in CASES {
            eprintln!("{kind:?} {scenario}");
            let dark = scenario.starts_with("dark");
            let scene = Scene {
                kind,
                dark,
                multi: scenario == "multi_control_screen",
                dense: scenario == "dense_text_backdrop",
                photo: scenario.contains("photo").then(|| gradient(dark)),
                disabled: false,
                values: Values::default(),
            };
            let s = run::measure(scene, scenario, dir.clone());
            let steady = &s.times[1..];
            assert!(steady.len() >= 60);
            let mut row = metrics(steady);
            row["component"] = json!(format!("{kind:?}"));
            row["scenario"] = json!(scenario);
            row["cold_start_ms"] = json!(s.times[0]);
            row["idle_offscreen_allocs"] = json!(s.idle);
            row["idle_frames"] = json!(s.idle_frames);
            row["glass_passes"] = json!(s.passes);
            row["glass_allocations"] = json!(s.allocations);
            row["pointer_down"] = json!(s.downs);
            row["pointer_up"] = json!(s.ups);
            row["screenshots"] = json!(s.shots);
            row["steady_ms"] = json!(steady);
            // measure panics at the first failed interaction invariant.
            row["assertions_passed"] = json!(true);
            rows.push(row);
            frames.extend_from_slice(steady);
            cold.push(s.times[0]);
            idle += s.idle;
            passes += s.passes;
        }
        let mut rollup = metrics(&frames);
        rollup["cold_avg_ms"] = json!(cold.iter().sum::<f64>() / cold.len() as f64);
        rollup["idle_offscreen_allocs"] = json!(idle);
        rollup["glass_passes"] = json!(passes);
        summary[format!("{kind:?}")] = rollup;
        all.extend(frames);
    }
    let report = json!({
        "host_os": env::consts::OS, "arch": env::consts::ARCH, "cpu": cpu(),
        "timestamp_unix_s": SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs(),
        "git_sha": command("git",&["rev-parse","HEAD"]),
        "git_dirty": command("git",&["status","--porcelain"]).map(|s|!s.is_empty()),
        "backend": "Skia CPU raster", "dpr": 2,
        "viewport_pt": [480,440], "resized_pt": [400,360],
        "debug_assertions": cfg!(debug_assertions),
        "timing": "First frame per fresh runtime/surface, shared process caches. Wall time from event dispatch through forced layout, paint and end. Animation clock advances 16 ms/frame. PNG encoding excluded. Nearest-rank p95, pooled steady frames.",
        "idle_probe": "Native glass scratch allocations during initial rest, hover, Tab focus, disabled, re-enabled and hover frames.",
        "results": rows, "summary": summary, "overall": metrics(&all),
        "failed_assertions": rows.iter().filter(|r|r["assertions_passed"]!=true).count()
    });
    fs::write(
        dir.join("metrics.json"),
        serde_json::to_vec_pretty(&report).unwrap(),
    )
    .unwrap();
}
