# rustls-dual-crypto-provider: Gotchas

> Possible runtime panic: 'no process-level CryptoProvider' when both ring and aws-lc-rs are linked.

- Any new binary or test that makes real TLS connections must call cc_providers::init_tls() first.
