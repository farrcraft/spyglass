//! `spyglass stats` on hand-written fixture worlds (`spyglass_oracle::fixtures`): the text,
//! `--json` and `--csv` forms give the library's numbers, for one seed and many. No game data
//! (ADR 0008), so these always run.

use std::path::Path;
use std::process::{Command, Output};

use serde_json::Value;
use spyglass::{AreaRequest, StatsArea, World};
use spyglass_oracle::fixtures;

fn spyglass(bundle: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_spyglass"))
        .arg("stats")
        .args(args)
        .arg("--bundle")
        .arg(bundle)
        .output()
        .unwrap()
}

fn ok(out: &Output) -> String {
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8(out.stdout.clone()).unwrap()
}

const AREA: [&str; 6] = ["--min", "-500,-300", "--max", "700,400", "--step", "32"];

/// The command the viewer's Area tab copies for the same job (`spyglass-viewer`'s
/// `the_copied_command_is_the_cli_s`), with the fixture's bundle for `--game-version test`:
/// the panel, the copied command and the CLI give the same numbers.
const VIEWER_COMMAND: &str = "spyglass stats --seed 7 --game-version test --min -500,-300                               --max 700,400 --step 32 --slime --patches minecraft:plains";

#[test]
fn json_is_the_library_s_answer() {
    let fixture = fixtures::structured_overworld(true);
    let path = fixture.path();
    let words: Vec<&str> = VIEWER_COMMAND.split_whitespace().collect();
    assert_eq!(&words[..2], ["spyglass", "stats"]);
    let mut args: Vec<&str> = Vec::new();
    let mut rest = words[2..].iter();
    while let Some(&word) = rest.next() {
        if word == "--game-version" {
            rest.next();
        } else {
            args.push(word);
        }
    }
    args.push("--json");
    let v: Value = serde_json::from_str(&ok(&spyglass(&path, &args))).unwrap();
    assert_eq!(v["format"], 1);
    assert_eq!(v["command"], "stats");
    assert_eq!(v["area"]["kind"], "box");
    assert_eq!(v["step"], 32);
    assert_eq!(v["biome_height"]["y"], 64);

    let world = World::open(&path).unwrap();
    let mut request = AreaRequest::new(StatsArea::Box {
        min: [-500, -300],
        max: [700, 400],
    });
    request.step = Some(32);
    request.slime_chunks = true;
    request.patches = vec![world.biome_query("minecraft:plains").unwrap()];
    let stats = world.session(7).unwrap().area_statistics(&request).unwrap();
    assert_eq!(v["samples"], stats.samples);
    let seed = &v["seeds"][0];
    assert_eq!(seed["seed"], 7);
    let biomes = seed["biomes"].as_array().unwrap();
    assert_eq!(biomes.len(), stats.biomes.len());
    for (ours, theirs) in stats.biomes.iter().zip(biomes) {
        assert_eq!(theirs["biome"], ours.biome.as_str());
        assert_eq!(theirs["samples"], ours.samples);
        assert_eq!(theirs["certain"], ours.certain);
        assert_eq!(theirs["possible"], ours.possible);
    }
    let structures = seed["structures"].as_array().unwrap();
    assert_eq!(structures.len(), stats.structures.len());
    for (ours, theirs) in stats.structures.iter().zip(structures) {
        assert_eq!(theirs["structure"], ours.structure.as_str());
        assert_eq!(theirs["count"], ours.starts.len());
        assert_eq!(theirs["certain"], ours.certain);
    }
    assert_eq!(
        seed["slime_chunks"].as_array().unwrap().len(),
        stats.slime_chunks.as_ref().unwrap().len()
    );
    let patches = seed["patches"][0]["patches"].as_array().unwrap();
    assert_eq!(patches.len(), stats.patches[0].patches.len());
    assert_eq!(patches[0]["samples"], stats.patches[0].patches[0].samples);
}

#[test]
fn text_csv_and_json_agree_across_seeds() {
    let fixture = fixtures::structured_overworld(false);
    let path = fixture.path();
    let dir = tempfile::tempdir().unwrap();
    let seeds = dir.path().join("seeds.txt");
    std::fs::write(&seeds, "3\n\n-12\nspyglass\n").unwrap();
    let seeds = seeds.to_str().unwrap();
    let with = |extra: &[&str]| {
        let mut args = AREA.to_vec();
        args.extend(["--seeds", seeds]);
        args.extend(extra);
        ok(&spyglass(&path, &args))
    };
    let v: Value = serde_json::from_str(&with(&["--json"])).unwrap();
    let rows = v["seeds"].as_array().unwrap();
    assert_eq!(rows.len(), 3);
    assert_eq!(rows[1]["seed"], -12);

    // The CSV's columns hold the JSON's counts.
    let csv = with(&["--csv"]);
    let mut lines = csv.lines();
    let header: Vec<&str> = lines.next().unwrap().split(',').collect();
    assert_eq!(&header[..2], ["seed", "samples"]);
    for (line, json) in lines.zip(rows) {
        let cells: Vec<&str> = line.split(',').collect();
        assert_eq!(cells.len(), header.len());
        assert_eq!(cells[0], json["seed"].to_string());
        assert_eq!(cells[1], v["samples"].to_string());
        for (name, cell) in header.iter().zip(&cells).skip(2) {
            if let Some(biome) = name.strip_prefix("biome ") {
                let samples = json["biomes"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .find(|b| b["biome"] == biome)
                    .map_or(0, |b| b["samples"].as_u64().unwrap());
                assert_eq!(*cell, samples.to_string(), "{name}");
            } else if let Some(structure) = name.strip_prefix("structure ") {
                let count = json["structures"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .find(|s| s["structure"] == structure)
                    .map_or(0, |s| s["count"].as_u64().unwrap());
                assert_eq!(*cell, count.to_string(), "{name}");
            }
        }
    }

    // One row per start, and as many as the JSON's starts.
    let positions = with(&["--csv", "--csv-positions"]);
    let starts: u64 = rows
        .iter()
        .flat_map(|r| r["structures"].as_array().unwrap())
        .map(|s| s["count"].as_u64().unwrap())
        .sum();
    assert_eq!(positions.lines().count() as u64, starts + 1);

    // Text gives each seed a line with its largest biome's share.
    let text = with(&[]);
    assert!(
        text.starts_with("-500 -300 to 700 400 at step 32"),
        "{text}"
    );
    for row in rows {
        let biome = &row["biomes"][0];
        let share = 10_000 * biome["samples"].as_u64().unwrap() / v["samples"].as_u64().unwrap();
        let line = format!(
            "Seed {}: {} {}.{:02}%",
            row["seed"],
            biome["biome"].as_str().unwrap(),
            share / 100,
            share % 100
        );
        assert!(text.contains(&line), "{line} in {text}");
    }
}

#[test]
fn bad_requests_fail() {
    let fixture = fixtures::overworld(&[], false);
    let path = fixture.path();
    for args in [
        &["--seed", "1"][..],
        &["--min", "0,0", "--max", "10,10"],
        &["--seed", "1", "--centre", "0,0"],
        &[
            "--seed",
            "1",
            "--min",
            "0,0",
            "--max",
            "4095,4095",
            "--step",
            "1",
        ],
        &[
            "--seed", "1", "--min", "0,0", "--max", "10,10", "--y", "4000",
        ],
        &[
            "--seed", "1", "--min", "0,0", "--max", "10,10", "--json", "--csv",
        ],
        &[
            "--seed",
            "1",
            "--min",
            "0,0",
            "--max",
            "10,10",
            "--csv-positions",
        ],
        &[
            "--seed",
            "1",
            "--min",
            "0,0",
            "--max",
            "10,10",
            "--patches",
            "nope",
        ],
    ] {
        let out = spyglass(&path, args);
        assert!(!out.status.success(), "{args:?} succeeded");
        assert!(out.stdout.is_empty(), "{args:?}");
    }
}
