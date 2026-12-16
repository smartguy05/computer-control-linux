# rustls-dual-crypto-provider: Completed

> Possible runtime panic: 'no process-level CryptoProvider' when both ring and aws-lc-rs are linked.

- 2026-12-16: Fixed preventively: init_tls() installs aws_lc_rs at startup
