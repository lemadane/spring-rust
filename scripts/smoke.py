#!/usr/bin/env python3
"""Smoke-test built examples, JSON log redaction and real Unix shutdown signals."""
import json
import os
from pathlib import Path
import signal
import subprocess
import tempfile
import time
import urllib.request

ROOT = Path(__file__).resolve().parents[1]


def check(binary, path, expected, shutdown):
    with tempfile.TemporaryDirectory(prefix="spring-rust-smoke-") as temporary:
        log = Path(temporary) / "output.jsonl"
        # Isolate configuration aliases; keep the normal executable environment.
        environment = {
            key: value for key, value in os.environ.items()
            if not key.startswith(("SPRING_", "SERVER_", "LOGGING_", "MANAGEMENT_"))
        }
        with log.open("w") as output:
            process = subprocess.Popen(
                [str(ROOT / "target/debug" / binary), "--server.port=0", "--logging.format=json"],
                cwd=temporary, env=environment, stdout=output, stderr=output,
            )
            try:
                deadline = time.monotonic() + 10
                address = None
                while time.monotonic() < deadline:
                    assert process.poll() is None, log.read_text()
                    for line in log.read_text().splitlines():
                        try:
                            event = json.loads(line)
                        except json.JSONDecodeError:
                            continue  # A concurrent write can leave a partial line.
                        address = event.get("fields", {}).get("address", address)
                    if address:
                        break
                    time.sleep(0.02)
                assert address, "server did not report readiness"
                request = urllib.request.Request(
                    f"http://{address}{path}?secret=DO_NOT_LOG_QUERY",
                    headers={"x-request-id": "smoke-upstream", "authorization": "Bearer DO_NOT_LOG_HEADER"},
                )
                with urllib.request.urlopen(request, timeout=3) as response:
                    assert response.status == 200
                    assert response.read().decode() == expected
                    assert response.headers["x-request-id"] == "smoke-upstream"
                if binary == "hello-world":
                    with urllib.request.urlopen(f"http://{address}/actuator/health", timeout=3) as response:
                        assert json.load(response) == {"status": "UP"}
                process.send_signal(shutdown)
                assert process.wait(timeout=5) == 0, log.read_text()
                text = log.read_text()
                assert "DO_NOT_LOG_QUERY" not in text
                assert "DO_NOT_LOG_HEADER" not in text
                events = [json.loads(line) for line in text.splitlines()]
                assert any(event.get("span", {}).get("request_id") == "smoke-upstream" for event in events), text
                assert any(event.get("fields", {}).get("message") == "draining HTTP requests" for event in events)
                print(f"PASS {binary}: HTTP, request ID, log redaction, {shutdown.name}")
            finally:
                if process.poll() is None:
                    process.kill()
                    process.wait()


if __name__ == "__main__":
    check("hello-world", "/api/hello", "Hello, World!", signal.SIGTERM)
    check("dependency-injection", "/api/greet/Rust", "Hello, Rust!", signal.SIGINT)
