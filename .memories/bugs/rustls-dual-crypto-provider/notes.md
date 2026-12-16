# rustls-dual-crypto-provider: Notes

> Possible runtime panic: 'no process-level CryptoProvider' when both ring and aws-lc-rs are linked.

- reqwest and tokio-tungstenite pull different rustls feature sets, so both providers are compiled in and rustls refuses to pick one.
