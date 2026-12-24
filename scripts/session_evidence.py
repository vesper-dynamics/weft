"""Check each PTY action against fresh Weft events, never a prompt echo."""

import json
import re


def position(path):
    return path.stat().st_size if path.is_file() else 0


def one_record(path, offset):
    if not path.is_file():
        raise AssertionError(f"missing {path.name}")
    with path.open("rb") as stream:
        stream.seek(offset)
        records = stream.readlines()
    if len(records) != 1:
        raise AssertionError(f"expected one new {path.name} event, got {len(records)}")
    return json.loads(records[0])


def summarize(call):
    # Keep payloads in the private trace. The report needs only measurements
    # and routing information for comparing runs with the same model profile.
    raw = call["request_body"]
    body = json.loads(raw)
    size = len(raw.encode())
    if not 0 < size <= call["input_limit"]:
        raise AssertionError("request exceeded configured wire budget")
    if call["external"] or not body.get("model"):
        raise AssertionError("expected a named loopback model")
    first_text = call["first_text_ms"]
    elapsed = call["elapsed_ms"]
    first_reasoning = call.get("first_reasoning_ms")
    signals = [ms for ms in (first_text, first_reasoning) if ms is not None]
    return {
        "role": call["role"],
        "output_tokens": body.get("max_tokens"),
        "reasoning_effort": body.get("reasoning_effort"),
        "model": body["model"],
        "port": call["port"],
        "outcome": call["outcome"],
        "request_bytes": size,
        "tools": len(body.get("tools", [])),
        "response_bytes": len(call["response_text"].encode()),
        "first_reasoning_ms": first_reasoning,
        "first_signal_ms": min(signals, default=None),
        "first_text_ms": first_text,
        "after_first_text_ms": elapsed - first_text if elapsed is not None and first_text is not None else None,
        "elapsed_ms": elapsed,
        "reasoning_bytes": call["reasoning_bytes"],
    }


def verify_inventory(calls, final):
    """Compare the compound answer against evidence in this request, never a saved host profile."""
    if len(calls) != 1:
        raise AssertionError("expected one synthesis call for the hardware inventory")
    body = json.loads(calls[0]["request_body"])
    packet = json.loads(body["messages"][-1]["content"])
    observations = {item["source"]: item.get("data", {}) for item in packet["observations"]}
    if set(observations) != {"memory", "cpu"} or body.get("tools"):
        raise AssertionError("expected just the requested CPU and RAM evidence")
    if re.search(r"\bMT\s*/\s*s\b", final, re.I):
        raise AssertionError("unexpected memory transfer rate in CPU/capacity answer")
    model = observations["cpu"].get("model")
    memory = observations["memory"]
    physical = memory.get("physical") or {}
    total = (memory.get("kernel") or {}).get("MemTotal")
    if not model or not total:
        raise AssertionError("CPU or memory source unavailable, cannot verify this inventory")
    # Recognize common model numbers without requiring exact vendor boilerplate.
    numbers = re.findall(r"\b[a-z]*\d{3,}[a-z0-9]*\b", model, re.I)
    if numbers and not any(re.search(r"\b" + re.escape(n) + r"\b", final, re.I) for n in numbers):
        raise AssertionError("reply omits the observed CPU model number")
    installed = physical.get("observed_gib") if physical.get("observed_slots_resolved") else None
    kernel = float(total.split()[0])
    expected = installed or kernel
    plain = re.sub(r"[*_]", "", final)
    sizes = re.findall(r"(?<![.\d])(\d+(?:\.\d+)?)\s*([KMGT]i?B)\b", plain, re.I)
    if not sizes:
        raise AssertionError("reply lacks observed RAM capacity in GiB")
    found = False
    for number, unit in sizes:
        tolerance = 0.5 * 10 ** -len(number.partition(".")[2])
        if unit.lower() != "gib" or min(abs(float(number) - v) for v in (kernel, expected)) > tolerance:
            raise AssertionError("unexpected RAM measurement or unit")
        found |= abs(float(number) - expected) <= tolerance
    if not found:
        raise AssertionError("reply omits the expected physical or kernel capacity")
    cpu = observations["cpu"]
    for number, label in re.findall(r"\b(\d+)[ -]+(logical CPUs?|threads?|(?:physical )?cores?)\b", plain, re.I):
        field = "physical_cores" if "core" in label.lower() else "logical_cpus"
        if cpu.get(field) != int(number) and f"{number}-{label}".lower() not in model.lower():
            raise AssertionError("CPU topology differs from the observed processor")


def verify_absence(calls, final):
    """Grade the named fixture independently of any earlier tool proposals."""
    if len(calls) != 1:
        raise AssertionError("expected one diagnosis")
    request = json.loads(calls[0]["request_body"])
    messages = request["messages"]
    if request.get("tools") or len(messages) != 2:
        raise AssertionError("expected no tools or dialogue for a known absence")
    observations = json.loads(messages[-1]["content"])["observations"]
    if len(observations) != 1:
        raise AssertionError("expected one metadata observation")
    item = observations[0]
    if (item.get("source") != "file_metadata" or item.get("entry_now") != "absent"
            or item.get("command") != "cat missing_file_for_fix.txt" or not item.get("exit")):
        raise AssertionError("expected the failed read and current missing entry")
    # "Cannot find the file" is an explanation. "find . -name ..." is a command.
    if re.search(r"\b(?:(?:ls|stat|touch)\s+[-./\w]|find\s+[-./])", final, re.I):
        raise AssertionError("diagnosis suggested another command")


def binary_size(value, divisor):
    """Recompute using decimal arithmetic, independently of Rust's integer formatter."""
    from decimal import Decimal, ROUND_HALF_UP
    if type(value) is not int or not 0 <= value < 2**64:
        raise AssertionError("invalid original size")
    return str((Decimal(value) / divisor).quantize(Decimal("0.01"), rounding=ROUND_HALF_UP))


def expected_rows(source, data, question):
    """Bind every displayed number to its label, unit and position in this sample."""
    rows = []
    if source == "packages":
        fields = {"manager", "installed"}
        if set(data) not in (fields, fields | {"explicit", "dependencies"}):
            raise AssertionError("unexpected package fields")
        rows.append(f"{data['manager']} · {data['installed']} installed packages")
        if "explicit" in data:
            if data["explicit"] + data["dependencies"] != data["installed"]:
                raise AssertionError("inconsistent package counts")
            rows.append(f"{data['explicit']} explicit · {data['dependencies']} dependencies")
    elif source == "filesystem":
        fields = ("total", "used", "available")
        allowed = {f"{name}_{unit}" for name in fields for unit in ("bytes", "gib")}
        if set(data) != allowed | {"mount", "used_percent"} or data["mount"] != "/":
            raise AssertionError("expected only root usage")
        for name in fields:
            size = binary_size(data[name + "_bytes"], 2**30)
            if size != data[name + "_gib"]:
                raise AssertionError("wrong GiB conversion")
            rows.append(f"/ · {name} {size} GiB")
        rows.append(f"/ · {data['used_percent']}% used")
    elif source == "processes":
        cpu = "by cpu" in question.lower()
        metric = "cpu_percent" if cpu else "rss_kib"
        fields = {"pid", "name", metric} if cpu else {"pid", "name", metric, "rss_mib"}
        if (set(data) != {"scope", "limit", "ranked", "partial"}
                or data["scope"] != "visible processes" or data["limit"] != 3
                or not 1 <= len(data["ranked"]) <= data["limit"]):
            raise AssertionError("expected only the requested process ranking")
        previous = float("inf")
        for row in data["ranked"]:
            if set(row) != fields or not 0 <= row[metric] <= previous:
                raise AssertionError("wrong process metric or ordering")
            previous = row[metric]
            if cpu:
                value = f"{row[metric]:.1f}% CPU"
            else:
                mib = binary_size(row[metric], 1024)
                if mib != row["rss_mib"]:
                    raise AssertionError("wrong MiB conversion")
                value = f"{mib} MiB RSS"
            rows.append(f"PID {row['pid']} · {value} · {row['name']}")
    elif source == "boot":
        allowed = {"scope", "sampled", "error_or_higher", "warning_only", "unreadable",
                   "older_entries_exist", "partial"}
        if (set(data) != allowed or not 0 <= data["sampled"] <= 40
                or data["error_or_higher"] + data["warning_only"] + data["unreadable"] != data["sampled"]
                or data["partial"] != (data["older_entries_exist"] or data["unreadable"] > 0)):
            raise AssertionError("expected consistent bounded boot counts")
        rows.append(f"Current boot · {data['sampled']} visible entries sampled")
        rows.append(f"{data['error_or_higher']} error or higher · {data['warning_only']} warning"
                    f" · {data['unreadable']} unreadable")
        if data["older_entries_exist"]:
            rows.append("Older entries excluded")
    elif source == "thermal":
        if set(data) != {"partial", "temperatures"} or not 1 <= len(data["temperatures"]) <= 12:
            raise AssertionError("expected bounded temperature readings")
        for reading in data["temperatures"]:
            if not re.search(r" -?\d+\.\d °C$", reading):
                raise AssertionError("missing labelled temperature")
            rows.append(reading)
    else:
        raise AssertionError("unknown measurement")
    if data.get("partial"):
        rows.append("Partial sample")
    return rows


def measurement_rows(source, calls, visible):
    """Require the actual PTY measurements and the matching isolated provider call."""
    if len(calls) != 1:
        raise AssertionError("a direct measurement needs one call")
    body = json.loads(calls[0]["request_body"])
    if body.get("tools") or len(body["messages"]) != 2:
        raise AssertionError("expected no tool schemas or dialogue")
    packet = json.loads(body["messages"][-1]["content"])
    items = packet["observations"]
    if len(items) != 1 or items[0]["source"] != source or "praxis" in packet:
        raise AssertionError("wrong diagnostic scope")
    data = items[0].get("data")
    if not data:
        raise AssertionError(f"{source} sample unavailable on this host")

    expected = expected_rows(source, data, packet["request"])
    shown = [line.removeprefix("  • ") for line in visible.splitlines() if line.startswith("  • ")]
    if shown != expected:
        raise AssertionError(f"{source} display differs from the measured rows or units")
    return items[0]["notes"]


def verify_measurement(source, calls, final, visible):
    notes = measurement_rows(source, calls, visible)
    key = final.strip()
    if key.startswith("```") and key.endswith("```"):
        key = key[3:-3].removeprefix("json").strip()
    if key.startswith('"') and key.endswith('"'):
        key = key[1:-1]
    ids = {"1": "scope", "2": "next", "3": "compare"}
    if key not in ids or key not in notes:
        raise AssertionError("model did not choose one supported note")
    shown_notes = [line for line in visible.splitlines() if line.startswith(("Note · ", "Local note · "))]
    if shown_notes != ["Note · " + notes[key]]:
        raise AssertionError("terminal note differs from the selected evidence")
    return ids[key]


def grade_diagnostic(source, calls, event, visible, summary):
    """Grade local output even when the only inference fails."""
    summary.update(measurement="unverified", inference="failed", fallback="none")
    if not calls:
        return
    summary["measurement"] = "failed"
    notes = measurement_rows(source, calls, visible)
    summary["measurement"] = "passed"
    if event.get("interpretation") in ("invalid_choice", "output_limit", "provider_error"):
        local = [line for line in visible.splitlines() if line.startswith(("Note · ", "Local note · "))]
        summary["fallback"] = "passed" if local == ["Local note · " + notes["1"]] else "failed"


def verify(action, debug, trace, offsets, args, results, workdir, visible=""):
    operation = action.get("operation") or action["control"].split()[0]
    event = one_record(debug, offsets[0])
    if event["operation"] != operation:
        raise AssertionError(f"expected a fresh {operation} event")
    role = action.get("inference")
    if not role:
        if event["ok"] is not True:
            raise AssertionError(f"{operation} did not succeed · check terminal.log")
        return
    if role not in ("primary", "worker"):
        raise ValueError("expected primary or worker inference")

    # Record attempted work even when a later quality or review check fails.
    size = event[role + "_request_bytes"]
    summary = {
        "sequence": event["sequence"], "operation": operation, "role": role,
        "request_bytes": size, "elapsed_ms": event["elapsed_ms"],
        "interpretation": event.get("interpretation"),
        "plan_route": event.get("plan_route"), "plan_retry": event.get("plan_retry", False),
        "answer_bytes": event.get("answer_bytes"), "review": event.get("review"),
        "inventory_sources": event.get("inventory_sources"), "calls": [],
    }
    results.append(summary)
    if not args.no_trace:
        row = one_record(trace, offsets[1])
        if row["event"] != event:
            raise AssertionError("trace and debug operation differ")
        calls = (row.get("capture") or {}).get("calls", [])
        summary["calls"] = [summarize(c) for c in calls]
        if "measurement" in action:
            grade_diagnostic(action["measurement"], calls, event, visible, summary)

    if event["primary_output_limit"]:
        phase = "during generation"
        if summary["calls"]:
            last = summary["calls"][-1]
            if last["reasoning_bytes"] and last["first_text_ms"] is None:
                phase = "while thinking before any answer"
        raise AssertionError(f"{operation} reached its output limit {phase}")
    if event["ok"] is not True:
        raise AssertionError(f"{operation} did not succeed · check terminal.log")
    if not size:
        raise AssertionError(f"{operation} lacks successful {role} inference")
    if operation in ("/ask", "/fix") and not event.get("answer_bytes"):
        if event.get("interpretation"):
            raise AssertionError(f"diagnostic selection failed · {event['interpretation']}")
        raise AssertionError("missing final answer")
    if "measurement" in action:
        if event.get("interpretation") not in ("scope", "next", "compare"):
            raise AssertionError("diagnostic selection fell back to a local note")
        if role == "worker" and (event["worker_route"] != "diagnostic" or event["worker_fallback"]
                or event["worker_accepted"] != 1 or event["primary_request_bytes"]):
            raise AssertionError("expected only the diagnostic worker")
    elif role == "worker" and (event["worker_route"] != "probe" or event["worker_fallback"]
                             or event["worker_accepted"] != 1 or event["primary_request_bytes"]):
        raise AssertionError("expected the worker alone to select the synthetic error")
    if "measurement" in action and (event.get("guide_route") != "diagnostic"
                                    or event.get("guide") != action["measurement"]
                                    or event.get("review") or not event["inspection"]):
        raise AssertionError("expected the requested diagnostic and no review")
    if action.get("verify_absence") and (event.get("review") or not event.get("inspection")):
        raise AssertionError("expected a metadata diagnosis without a proposal")
    if "review" in action and event.get("review") != action["review"]:
        raise AssertionError(f"expected a validated {action['review']} for review")
    if "inventory_sources" in action and event.get("inventory_sources") != action["inventory_sources"]:
        raise AssertionError("missing inventory sources")

    if action.get("plan_route"):
        if event.get("plan_route") != action["plan_route"]:
            raise AssertionError("expected the guided planning procedure")
        for label in ("exact bytes and owner execute bit · greet.sh", "exact bytes · README.md"):
            if "Check  " + label not in visible:
                raise AssertionError("plan lacks the expected file checks")
    if args.no_trace:
        return

    matching = [c for c in summary["calls"] if c["role"] == role]
    if not matching or matching[-1]["outcome"] != "complete":
        raise AssertionError(f"missing completed {role} request")
    if operation == "/plan":
        outcomes = [c["outcome"] for c in matching]
        expected = ["output_limit", "complete"] if event.get("plan_retry") else ["complete"]
        if outcomes != expected or (len(matching) > 1 and
                (matching[0]["first_text_ms"] is not None or not matching[0]["reasoning_bytes"])):
            raise AssertionError("unexpected planning attempts")
    if sum(c["request_bytes"] for c in matching) != size:
        raise AssertionError("trace and debug byte counts differ")
    model = args.expect_model if role == "primary" else args.expect_worker
    if model and any(c["model"] != model for c in matching):
        raise AssertionError(f"unexpected {role} model · expected {model}")
    final = next(c["response_text"] for c in reversed(calls) if c["role"] == role)
    if not final.strip():
        raise AssertionError("empty final response")
    if "measurement" in action:
        key = verify_measurement(action["measurement"], calls, final, visible)
        if event.get("interpretation") != key:
            raise AssertionError("diagnostic trace and model selected different notes")
        summary["inference"] = "passed"
    if action.get("verify_absence"):
        verify_absence(calls, final)
    if action.get("verify_inventory"):
        verify_inventory(calls, final)
    if action.get("verify_focus"):
        request = json.loads(calls[-1]["request_body"])
        task = json.loads(request["messages"][-1]["content"])["praxis"]
        focus = task["focus"]
        if task["steps"] != 2 or focus["status"] != "proposed" or task["latest_attempt"] is not None:
            raise AssertionError("expected two unexecuted steps")
        check = focus.get("check") or {}
        if check.get("kind") != "file_exact" or check.get("executable") is not True or not check.get("bytes"):
            raise AssertionError("focus lacks content and permission evidence")
        intended = (focus["title"] + " " + focus["intended_command"]).lower()
        if "greet.sh" not in intended or "greet.sh" not in final.lower() or "owner execute bit" not in focus["verify"]:
            raise AssertionError("answer did not identify the file in the focused step")
    for pattern in action.get("reply_matches", []):
        pattern = pattern.replace("{basename}", re.escape(workdir.name))
        if not re.search(pattern, final, re.I):
            raise AssertionError(f"final response missing {pattern!r}")


def approve_fixture(action, execute, workdir):
    """Only the fixed demo is pre-approved. Never derive approval from PTY output."""
    name = "hello-weft.txt"
    original = "Hello from Weft"
    before, after = {
        "create": (None, original),
        "edit": (original, "Hello again from Weft"),
    }[action["fixture"]]
    target = workdir / name
    if target.is_symlink() or (target.read_bytes() if target.exists() else None) != (
            before.encode() if before is not None else None):
        raise AssertionError("unexpected fixture before review")
    # Only a new host with typed review telemetry can reach this point.
    # The host checks full path + old/new bytes and rechecks disk freshness.
    approval = json.dumps(dict(root=str(workdir), path=name, before=before, after=after))
    execute({"control": "/apply --exact " + approval, "operation": "/apply"})
    if target.is_symlink() or not target.is_file() or target.read_bytes() != after.encode():
        raise AssertionError("fixture contents differ after review")
