# packaging: Gotchas

> packaging/*, scripts/*, .github/workflows/ci.yml.

- The scripts were syntax-checked (`bash -n`) but not executed. huggingface.co was unreachable from the build container.
- The planned systemd user unit was dropped because portals need the .desktop app ID (ADR 0004).
