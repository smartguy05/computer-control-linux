# rustls-dual-crypto-provider: Todos

> Possible runtime panic: 'no process-level CryptoProvider' when both ring and aws-lc-rs are linked.

- [ ] Confirm on a release build that no TLS client is built before init_tls()
