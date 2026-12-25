# Benchmark protocol (no results yet)

No performance or AI-token savings have been measured or claimed. A future benchmark
milestone must include executable harnesses and raw results before advertising gains.

Compare equivalent endpoints against plain Axum, Spring Boot Java 21, Java 21 with
virtual threads, and GraalVM Native Image when supported. Pin source revisions,
compiler/JDK/runtime versions, dependency locks, container bases, flags, CPU/memory
limits, OS/kernel, database versions and connection pool limits. Keep business logic,
serialization, auth, logging and transport/TLS settings equivalent.

Run startup-to-readiness trials separately from warm steady-state load. Separate
cold and warm filesystem cache results. Record idle/peak RSS, CPU utilization,
startup time, requests/sec, average/P95/P99 latency, errors, concurrent connections,
executable/container size and database workload throughput/latency. Use a separate
load-generator host, fixed offered load/concurrency schedules and sufficient repetitions;
report confidence intervals and raw samples, including failed runs. Do not equate
load-generator throughput with server capacity under overload.

Database workloads require identical schemas, datasets, queries, indexes, migrations,
transaction isolation and pool sizing. Save host telemetry and generator settings.
For AI-assistance evaluation, use fixed tasks and acceptance tests, record model and
prompt versions, context size, generated/edited LOC, elapsed time and actual token
usage over repeated trials. Do not infer token savings from source-code brevity.
