//! Exercise command deadlines without starting Excel or leasing profiles.
use super::*;
use clap::Parser;
use std::os::windows::process::CommandExt;

fn host(timeout: Duration) -> Result<(ExcelHost, mpsc::Sender<Result<Value>>)> {
    // MORE keeps a harmless input pipe open; replies are supplied by the test.
    let mut child = Command::new("more.com")
        .creation_flags(0x0800_0000)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()?;
    let input = BufWriter::new(child.stdin.take().context("Missing test stdin")?);
    let (sender, responses) = mpsc::channel();
    Ok((
        ExcelHost {
            child,
            input,
            responses,
            timeout,
            residents: BTreeMap::new(),
            profiles: BTreeMap::new(),
            operation_measurements: Vec::new(),
        },
        sender,
    ))
}

fn telemetry(output: &Path) -> Result<Telemetry> {
    std::fs::create_dir_all(output)?;
    let args = super::super::Args::try_parse_from([
        "targeted-comparison",
        "--original",
        "unused-original.xlsx",
        "--default",
        "unused-transformed.xlsx",
        "--output",
        output.to_str().context("Non-UTF8 test output")?,
    ])?;
    Telemetry::start(&args)
}

#[test]
fn delayed_close_reply_uses_the_configured_deadline() -> Result<()> {
    let output = std::env::temp_dir().join(format!("close-deadline-{}", uuid::Uuid::new_v4()));
    let telemetry = telemetry(&output)?;
    let (mut host, sender) = host(Duration::from_secs(25))?;
    let reply = thread::spawn(move || {
        // The observed resident cleanup exceeded the old 15-second close cap.
        thread::sleep(Duration::from_secs(16));
        let _ = sender.send(Ok(json!({"ok":true,"result":{"closed":true}})));
    });
    let result = host.close_workbook(LaneId::SDR, &telemetry);
    reply.join().expect("Close reply thread panicked");
    drop(host);
    drop(telemetry);
    std::fs::remove_dir_all(output)?;
    result
}

#[test]
fn close_still_requires_an_exit_receipt_and_a_bounded_reply() -> Result<()> {
    let output = std::env::temp_dir().join(format!("close-failure-{}", uuid::Uuid::new_v4()));
    let telemetry = telemetry(&output)?;
    let (mut unconfirmed, sender) = host(Duration::from_secs(1))?;
    sender.send(Ok(json!({"ok":true,"result":{"closed":false}})))?;
    assert!(unconfirmed.close_workbook(LaneId::SDR, &telemetry).is_err());
    drop(unconfirmed);
    let (mut silent, _sender) = host(Duration::from_millis(150))?;
    let started = Instant::now();
    assert!(silent.close_workbook(LaneId::SDR, &telemetry).is_err());
    assert!(started.elapsed() < Duration::from_secs(2));
    drop(silent);
    drop(telemetry);
    std::fs::remove_dir_all(output)?;
    Ok(())
}

#[test]
fn rebuild_receives_terminal_replies_after_its_calculation_budget() -> Result<()> {
    for successful in [false, true] {
        let output = std::env::temp_dir().join(format!("rebuild-response-{}", uuid::Uuid::new_v4()));
        let telemetry = telemetry(&output)?;
        let (mut host, sender) = host(Duration::from_secs(1))?;
        let reply = thread::spawn(move || {
            thread::sleep(Duration::from_secs(2));
            let response = if successful {
                json!({"ok":true,"result":{"saved":true}})
            } else {
                json!({"ok":false,"error":"Targeted rebuild did not finish"})
            };
            let _ = sender.send(Ok(response));
        });
        let result = host.recalculate_workbook(LaneId::OR, &telemetry);
        reply.join().expect("Rebuild reply thread panicked");
        if successful {
            result?;
        } else {
            let error = result.expect_err("A failed rebuild must remain a failure").to_string();
            assert!(error.contains("Targeted rebuild did not finish"), "{error}");
            assert!(!error.contains("did not reply"), "Terminal reply was lost: {error}");
        }
        drop(host);
        drop(telemetry);
        std::fs::remove_dir_all(output)?;
    }
    Ok(())
}

#[test]
fn rebuild_response_grace_does_not_allow_an_unbounded_silent_host() -> Result<()> {
    let output = std::env::temp_dir().join(format!("rebuild-silent-{}", uuid::Uuid::new_v4()));
    let telemetry = telemetry(&output)?;
    let (mut host, _sender) = host(Duration::from_secs(1))?;
    let started = Instant::now();
    assert!(host.recalculate_workbook(LaneId::OR, &telemetry).is_err());
    assert!(started.elapsed() < Duration::from_secs(20));
    drop(host);
    drop(telemetry);
    std::fs::remove_dir_all(output)?;
    Ok(())
}
