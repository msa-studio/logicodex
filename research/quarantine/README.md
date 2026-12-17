# Quarantine

Sources moved here by MOD-03 (`OD-MOD-BC-03-QUARANTINE-01`, 2026-12-18). They are
not part of the crate, not compiled, and not gated as production code.

- Origin commit: `0b80e47`
- Reason: never compiled
- Restoration requires all of: an approved RFC, a lifecycle classification,
  compilation under a declared profile, and passing gates.
- Deletion requires a separate owner decision.

| Original path | New path | Lines | SHA-256 | Origin commit | Reason |
|---|---|---:|---|---|---|
| `src/net/affinity.rs` | `research/quarantine/net/affinity.rs` | 159 | `1a3a355533742205151c1c2f0133f0f4a4646fad100a2495a7b9f0d5de3912ec` | `0b80e47` | never compiled |
| `src/net/connection.rs` | `research/quarantine/net/connection.rs` | 319 | `d0069c1cc2afa074186ba18925425ebdc2933a31317dd1439e12cc124adefc20` | `0b80e47` | never compiled |
| `src/net/event.rs` | `research/quarantine/net/event.rs` | 66 | `01f558062ea251afa32c9eab01967bfdcef1f26e30cc481d33365bbd7230a633` | `0b80e47` | never compiled |
| `src/net/host_reactor.rs` | `research/quarantine/net/host_reactor.rs` | 389 | `115ebb25ddab33a656bac966654b03879a3be109ed947a8eb4ef002496a535c3` | `0b80e47` | never compiled |
| `src/net/mod.rs` | `research/quarantine/net/mod.rs` | 38 | `b345e415fcb18bc9b4f5aeee1aaacccc8125f7e35da2190cd0c924767ba61453` | `0b80e47` | never compiled |
| `src/net/policy.rs` | `research/quarantine/net/policy.rs` | 138 | `a23e9e8bb7b40d31dfbf939c4b28a27e259fb597c384a6750741325adda31efc` | `0b80e47` | never compiled |
| `src/net/reactor.rs` | `research/quarantine/net/reactor.rs` | 432 | `ad3d38b3e47406aa0ee03ed618c8c145adce51bdffa6e0a353527a1cad40bb7c` | `0b80e47` | never compiled |
| `src/net/service.rs` | `research/quarantine/net/service.rs` | 276 | `72d4c91e4c6375aa973d85d42cf05992954f4ecad085e64afe67ce1f4c60c31f` | `0b80e47` | never compiled |
| `src/net/shard_local_pool.rs` | `research/quarantine/net/shard_local_pool.rs` | 161 | `da60e75999246a570579eaef59539ab378fe000b4b144aeb3d75b214bfa7888c` | `0b80e47` | never compiled |
| `src/net/sharded_reactor.rs` | `research/quarantine/net/sharded_reactor.rs` | 348 | `f4d0d5b5085c44b0546aca84ac72dcc1557201dc5ed6d173cdfa37e800be4e46` | `0b80e47` | never compiled |
| `src/os/interrupts.rs` | `research/quarantine/os/interrupts.rs` | 439 | `faf5446b289c6d1e2e5bd7f612de8168b23eb9544787092dc48c3436f006c7ea` | `0b80e47` | never compiled |
| `src/os/source_provider.rs` | `research/quarantine/os/source_provider.rs` | 187 | `25ee253432c374fdc09a4a5f487d5e311ae36dc3ef2e206e74536ae3948a0322` | `0b80e47` | never compiled |

Total: 12 files, 2952 lines.

`net/nr2-m3-sites.json` holds the 67 `m3` classification entries removed from `docs/governance/nr2-message-classification.json`; it is evidence, not one of the 12 moved sources.
