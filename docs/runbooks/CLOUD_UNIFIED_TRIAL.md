# Cloud acceptance and timings - October 13, 2026

All durations are seconds. Current acceptance is **cloud elapsed <= 1.10 x eligible Mac elapsed**. Eligibility requires the same required operation and consumed public inputs, comparable cache conditions, and equivalent whole-command clock boundaries. Existing single observations remain single observations; retained medians remain historical medians. No new five-run requirement or 0.90 multiplier applies.

This table preserves measured outcomes, including failures. Passing a source check, generating an artifact, delivering it, verifying the running service, and observing the phone are separate results. Nested phases overlap whole-command clocks and must not be added into a fabricated journey total. Model scheduling/thinking is excluded except where explicitly stated. The active machine now generates artifacts; the server receives and runs them.

## Current proof and targets

### Fully cached d117 deployment

| Latest standard Housekeeper deployment | Fully cached Mac | Fully cached Cursor | Qualification |
| --- | ---: | ---: | --- |
| Whole command | **24.306051 s** | **61.159 s** | **2.516204710 times Mac (151.6205% slower)**; limit **26.7366561 s**, missed by **34.4223439 s**. Parity target failed. |
| Included local artifact generation | 4.945 s | 3.259 s | Both 6/6/7 cached markers, no package compilation. |
| Included compressed upload | 2.703 s | 28.771 s | Exact image/Tiny reuse; this measured small bundle phase completed in under 30 s. |
| Complete compressed main bundle | 2,015,466 bytes | 2,016,855 bytes | Normal owner output from filesystem metadata before cleanup. |
| Included image admission | 0.960 s | 1.301 s | Existing exact verification retained on reuse hits. |
| Included service activation | 1.278 s | 1.671 s | Only Housekeeper recreated. |
| Included standard validation | 4.364 s | 6.991 s | Selected-service acceptance passed on both. |

Both used clean source `d1171b31ca9b776d33c7bc04f6ea154223b28d39`, public fingerprint `a881c482f23f96b3de220857ed0b4c748416712b55d33ff168257a6c71a60def`, the same required operation/cache conditions and whole-command clock boundaries. This is an **eligible observed fully cached pair**. Both exited 0 with all 25 phases successful; Mac's 19 checks and ROOT's ten independent Cursor checks passed. Releases were Mac `20261013T115137Z` and Cursor `20261013T120320Z`. Fresh image/receipt, Tiny's four files and pinned Mac base, torrent counts/storage and all other 15 containers matched; one torrent was admitted with zero waiting/rejected/requested deletions. Mirror audit 3, guarded pull 0 and clean re-audit 0 preserved all private/other fields. Task connection/config/process cleanup and lock release completed; the existing daemon, stopped Mac engine and shared caches were preserved.

Cursor's command ran **12:03:14-12:04:16 UTC**; its **305 s** assistant turn is separate and has no Mac-turn pair. Both archive lengths came from the pack owner's ordinary output, without a watcher, extra content read/hash, repack or argument inspection. This does not backfill the earlier missing length or prove **41 MB in under 30 seconds**. Codex has now proved standalone Satiksme build/artifact capability, with an enclosing-status caveat and blocked delivery described in [provider proof and gaps](#provider-proof-and-gaps).

<details>
<summary>All 25 phases in the d117 fully cached pair</summary>

All phases returned `ok`; durations are included in the whole-command clocks.

| Phase | Mac seconds | Cursor seconds |
| --- | ---: | ---: |
| resolve_current_release | 0.128 | 0.373 |
| snapshot_running_services | 2.209 | 4.130 |
| package_release | 0.749 | 0.605 |
| build_images | 4.945 | 3.259 |
| mirror_push | 0.431 | 0.789 |
| prepare_ticket_permissions | 0.325 | 0.873 |
| prepare_host | 0.956 | 1.822 |
| install_config_tools | 0.497 | 0.723 |
| upload_release | 2.703 | 28.771 |
| install_meshcentral_cert_runtime | 0.006 | 0.004 |
| adopt_tiny_vless | 0.008 | 0.004 |
| render_tunnels | 0.398 | 0.775 |
| prepare_jellyfin | 0.006 | 0.004 |
| prepare_compose | 0.584 | 0.880 |
| load_images | 0.960 | 1.301 |
| prepare_qbittorrent | 0.006 | 0.004 |
| activate_services | 1.278 | 1.671 |
| stabilize_limits | 1.535 | 1.786 |
| restart_tiny_vless | 0.006 | 0.004 |
| bootstrap_jellyfin | 0.006 | 0.004 |
| publish_qbittorrent | 0.005 | 0.004 |
| publish_jellyfin | 0.006 | 0.003 |
| validate_release | 4.364 | 6.991 |
| commit_tiny_vless | 0.006 | 0.004 |
| post_deploy_maintenance | 0.627 | 0.522 |

</details>

<details>
<summary>Current source checks, connection and useful Git handover</summary>

| Operation | Actual clock | Qualification |
| --- | ---: | --- |
| Ordinary infrastructure / logging checks | 151.676600 / 20.421664 s | Cleanup/archive-metric source checks passed; separate from deployment. |
| Satiksme service source check | 11.56 s | Passed; source-copy recipe remains 98 lines with 11 additions/11 deletions. |
| Cursor connection-only command on `07b85993` | 5.438759 s | 11:45:16-11:45:21 UTC; passed; SSH config/runtime/processes cleaned and lock released. No Mac pair or full-deploy timing. |
| Cursor useful mirror-source handover | 2.565424 s | 12:23:47-12:23:50 UTC, exit 0; the two accepted mirror paths reached shared `main` as `5695c7ad0cbaf6d1c7bd6a763446c6af37d30f08`, remote equal/ahead 0/incoming 0/clean. |

The Git assistant turn was 74 s, separate from its command. ROOT independently received the commit, verified release metadata byte equality and manifest differences limited to the pull timestamp. This is useful normal source handover, not isolated push throughput, a provider-paired timing or a whole development journey. Historical Git/access rows remain below.

</details>

## Historical deployment observations

### Earlier changed-package artifact reuse

Saved source `59c9547a8d7fe26f3ff93bfeb71fcb85ed7b81b1` completed one standard Housekeeper deployment on each machine. Both compiled the changed `arbuzas-tools` package once, retained dependency/layer caches with 3/6/7 cached markers, and hit exact image/Tiny reuse. Their clean source, public fingerprint `0cd32128c6a7567f424231f5828d74ff536211c72660550b52a8e6539d69c8cc`, required operation and whole-command clock boundaries match. Independent acceptance closed: this is an **eligible observed changed-package pair**, not a fully warm pair.

| Earlier artifact-reuse standard Housekeeper deployment | Mac, changed tools | Cursor, changed tools | Qualification |
| --- | ---: | ---: | --- |
| Whole command | **70.931259 s** | **91.155 s** | **1.285117468 times Mac (28.51% slower)**; limit **78.0243849 s**, missed by **13.1306151 s**. Parity target failed. |
| Included local artifact generation | 48.382 s | 29.200 s | Each compiled `arbuzas-tools` once; Tiny and Housekeeper had no package compilation. |
| Included compressed upload | 2.496 s | 21.233 s | Exact image and Tiny reuse hits; actual upload-owner clocks. |
| Complete compressed main bundle | 2,015,374 bytes | **Unavailable** | Cursor's owner-created archive was removed before metadata capture; no inference or repack. |
| Included image admission | 1.010 s | 1.336 s | Exact image verification retained despite omitted archives. |
| Included service activation | 1.318 s | 1.732 s | Only Housekeeper recreated. |
| Included standard validation | 4.332 s | 7.180 s | Both selected-service validations passed. |

Mac release `20261013T110026Z` exited 0 with all 25 phases and 19 acceptance checks passed. The generated image receipt and running image matched; the received release omitted the image archive. Tiny's two programs and two receipts matched local artifacts, shared the pinned base's inodes and left that base unchanged. Eight installed operators, 54 public runtime files and required inputs matched; compiler-only, duplicate and stale paths were absent. One admitted torrent, zero waiting/rejected/requested deletions, storage and the other 15 container identities were preserved. Owned upload paths were removed and public artifacts remained regular-user accessible.

Cursor's command ran **11:11:16-11:12:47 UTC**, exited 0 with all 25 phases successful and activated release `20261013T111121Z`. ROOT's independent observation at **11:16:34.991 UTC** closed all nine checks: exact clean release/source/image/receipt, healthy status aged 27.291518 s, preserved torrent counts/storage and all other 15 containers, absent received image archive, and all four Tiny files matching Mac's hashes/inodes/ownership/modes. The official assistant turn was **287 s**, distinct from the 91.155 s command and without a measured Mac-turn pair. Its fresh local image archive was 6,045,287 bytes; that is not the main-bundle upload length. No bundle reread, repack or redeployment filled that missing metadata.

Both mirror closures passed audit 3, guarded pull 0 and clean re-audit 0. Relative to Mac's accepted release, only Cursor's release ID changed; relative to saved HEAD, three public identity fields changed. All private and other release fields stayed equal. Runtime/source ownership returned to ROOT; the temporary Mac engine was stopped, caches/global context preserved, and Cursor's task connection removed with its existing Docker daemon preserved.

Included cloud upload fell **146.780 to 21.233 s (85.5341%)**; Mac's actual main payload fell **11,162,077 to 2,015,374 bytes (81.9445%)**. These are observed changes from the earlier runtime-only pair. No cloud byte-size reduction was measured in this pass, and these changed-package whole clocks are not a qualified comparison with fully warm pairs. This pair missed the parity target; **41 MB in under 30 seconds remained unproved**.

<details>
<summary>All 25 phases in the earlier changed-package reuse pair</summary>

All phases returned `ok`; durations are included in the whole-command clocks.

| Phase | Mac seconds | Cursor seconds |
| --- | ---: | ---: |
| resolve_current_release | 0.131 | 0.381 |
| snapshot_running_services | 2.201 | 4.513 |
| package_release | 0.719 | 0.597 |
| build_images | 48.382 | 29.200 |
| mirror_push | 0.408 | 0.799 |
| prepare_ticket_permissions | 0.279 | 0.696 |
| prepare_host | 0.853 | 1.834 |
| install_config_tools | 4.703 | 0.791 |
| upload_release | 2.496 | 21.233 |
| install_meshcentral_cert_runtime | 0.006 | 0.005 |
| adopt_tiny_vless | 0.006 | 0.004 |
| render_tunnels | 0.371 | 0.777 |
| prepare_jellyfin | 0.006 | 0.004 |
| prepare_compose | 0.528 | 0.890 |
| load_images | 1.010 | 1.336 |
| prepare_qbittorrent | 0.006 | 0.004 |
| activate_services | 1.318 | 1.732 |
| stabilize_limits | 1.502 | 1.895 |
| restart_tiny_vless | 0.005 | 0.003 |
| bootstrap_jellyfin | 0.006 | 0.003 |
| publish_qbittorrent | 0.006 | 0.004 |
| publish_jellyfin | 0.005 | 0.003 |
| validate_release | 4.332 | 7.180 |
| commit_tiny_vless | 0.005 | 0.004 |
| post_deploy_maintenance | 0.504 | 0.576 |

</details>

### Earlier runtime-only warm pair

Saved source `2b414d9be88e8fb45a780eae5f0a4fc96858d8d2` packs only the runtime main bundle. It removes **24,129,921 raw bytes** and retains **17,268,301 raw public bytes**; the only newly excluded served-static file is stale Train `live-client.js`. Source stays on the active build machine, operator programs use their existing verified installation/staging owners, and Tiny retains its required source-bound verification inputs.

| Earlier runtime-only standard Housekeeper deployment | Warm Mac | Warm Cursor | Qualification |
| --- | ---: | ---: | --- |
| Whole command | **24.709 s** | **179.584 s** | Eligible observed pair: cloud is **7.268 times Mac** and exceeds the **27.1799 s** limit. Parity target failed. |
| Included local artifact generation | 4.782 s | 3.301 s | Both sets of three builds were fully cached: 6/6/7 steps, zero package compilation. |
| Included compressed upload | 3.085 s | 146.780 s | Existing upload owner; that warm cloud upload exceeded 30 seconds. |
| Complete compressed main bundle | 11,162,077 bytes | 11,178,036 bytes | Actual upload-owner lengths; no bundle reread or repack. |
| Included image admission | 0.939 s | 1.294 s | Completed images verified and loaded. |
| Included service activation | 1.308 s | 1.634 s | Only Housekeeper recreated. |
| Included standard validation | 4.954 s | 7.307 s | Selected-service acceptance passed on both. |

The Mac command exited 0 with all 25 phases successful, release `20261013T095308Z`, source fingerprint `17a9145bcefbdc668b658f7c74c7c36ce00da7469927794243c96e609fe20665`. Independent acceptance verified the running image, all eleven stripped local Linux programs, eight installed programs, two received Tiny programs/receipts, served static roots and migration/config inputs. Compilation-only, duplicate and stale paths were absent. One admitted torrent/storage figures, zero requested deletions and all other 15 container identities were preserved. Mirror audit returned expected drift 3, guarded pull passed, only three public identity fields changed with all other/private fields preserved, and re-audit was clean. Runtime/source ownership returned; the temporary Mac engine was stopped, shared caches and global Docker context preserved.

Cursor's enclosing command ran **10:00:05-10:03:05 UTC**, exited 0 with all 25 phases successful, and activated release `20261013T100010Z`. Its clean saved commit, public-source fingerprint `17a9145bcefbdc668b658f7c74c7c36ce00da7469927794243c96e609fe20665`, cache counts and required operation match Mac. This establishes the eligible observed warm comparison above; it does not establish compiler throughput or a hardware guarantee. The official assistant turn took **423 s**, including preparation and handover, distinct from the 179.584 s command and without a measured Mac-turn pair.

ROOT's independent after-read closed all eleven acceptance checks: exact release/source/fingerprint, running image equal to the official Cursor receipt, healthy fresh status, one admitted torrent with zero waiting/rejected/requested deletions, unchanged storage and all other 15 container identities/images/start/running states. Mirror closure was clean with only three public identity changes and the private token/other fields preserved. The task Tailscale process was removed, the existing daemon preserved, and runtime ownership returned.

Mac's compressed main bundle shrank **19,921,481 to 11,162,077 bytes (43.97%)**; Cursor's shrank **19,904,368 to 11,178,036 bytes (43.84%)**, with included cloud upload **239.731 to 146.780 s (38.77%)**. These are observed payload/upload reductions through the same full main owner. Warm whole commands are not qualified speed comparisons with the earlier fresh-compilation totals of 224.631/385.991 s. Those warm runs missed the eligible parity and cloud transfer targets.

<details>
<summary>All 25 phases in the earlier runtime-only pair</summary>

All phases returned `ok`; these durations are included in the whole-command clocks.

| Phase | Mac seconds | Cursor seconds |
| --- | ---: | ---: |
| resolve_current_release | 0.129 | 0.374 |
| snapshot_running_services | 2.237 | 4.331 |
| package_release | 0.748 | 0.633 |
| build_images | 4.782 | 3.301 |
| mirror_push | 0.399 | 0.810 |
| prepare_ticket_permissions | 0.279 | 0.722 |
| prepare_host | 0.892 | 1.659 |
| install_config_tools | 0.580 | 0.771 |
| upload_release | 3.085 | 146.780 |
| install_meshcentral_cert_runtime | 0.007 | 0.004 |
| adopt_tiny_vless | 0.006 | 0.004 |
| render_tunnels | 0.378 | 0.747 |
| prepare_jellyfin | 0.007 | 0.004 |
| prepare_compose | 0.694 | 0.902 |
| load_images | 0.939 | 1.294 |
| prepare_qbittorrent | 0.007 | 0.004 |
| activate_services | 1.308 | 1.634 |
| stabilize_limits | 1.475 | 1.747 |
| restart_tiny_vless | 0.005 | 0.004 |
| bootstrap_jellyfin | 0.006 | 0.004 |
| publish_qbittorrent | 0.005 | 0.006 |
| publish_jellyfin | 0.007 | 0.004 |
| validate_release | 4.954 | 7.307 |
| commit_tiny_vless | 0.007 | 0.003 |
| post_deploy_maintenance | 0.497 | 0.556 |

</details>

### Earlier stripping and fresh-compilation observations

Source `53f0ca3a180ddd3b2202382ef5ab8ade280f45f2` removes native release symbols and excludes stale `web-client/dist`, nested Mac metadata and Tuvuma design references from staging. No deployment path, dependency or option was added. The same nine Linux operator programs shrank from **18,721,568 to 14,677,744 bytes (21.6%)**; their Rust source, lockfile and Docker recipe were unchanged. Twenty rebuilt Mac programs shrank by **18.1%**; three checked help commands remained byte-for-byte identical. Infrastructure, logging and focused real staging/failure checks passed.

The Mac completed one standard deployment, release `20261013T085010Z`, from clean saved source with all 25 phases successful. Its first new-profile build compiled dependencies for both operator packages; the Housekeeper image reused seven cached steps. The current release also includes the two required Tiny programs introduced by `ec06722d`: **eleven stripped Linux programs total**, plus two Tiny receipts. This larger program scope prevents claiming a full-bundle size win against the older nine-program Cursor package.

| Earlier standard Housekeeper deployment | Mac | Cursor | Qualification |
| --- | ---: | ---: | --- |
| Whole command | **224.631 s** | **385.991 s** | Enclosing command, including access/cleanup; both passed. |
| Included local artifact generation | 200.021 s | 101.141 s | Both compiled native programs; Housekeeper image cached. |
| Included native-tool installation | 4.546 s | 0.730 s | Mac installed the changed tools; Cursor followed that installation. |
| Included compressed upload | 3.604 s | 239.731 s | Bundles: Mac 19,921,481 bytes; Cursor 19,904,368 bytes, captured at the actual upload owner. |
| Included image admission | 0.964 s | 1.341 s | Verify/load completed image. |
| Included service activation | 1.543 s | 2.150 s | Only Housekeeper recreated. |
| Included standard validation | 4.297 s | 7.378 s | Actual selected-service acceptance. |

Mac's running image and all eleven received programs/receipts matched its generated artifacts. Eight installed programs matched with root ownership and mode 0755. Housekeeper was healthy; one admitted torrent, storage figures and all other 15 container identities were preserved, with zero requested deletions. Guarded mirror reconciliation ended clean. Its source fingerprint is `a31bddd6aa70684037adc342cee55a561442d4c0b235847747bbd10b8dd3d384`. Mac's temporary engine was stopped afterward; shared caches and global Docker context were preserved.

Cursor's command ran **09:00:46-09:07:12 UTC**, release `20261013T090052Z`; all 25 phases passed. Its two native package compiles took 50.73 s and 45.80 s inside artifact generation; the Housekeeper image reused seven cached steps. The official chat reported **12 min 17 s** for the broader assistant turn, including preparation and handover; this is distinct from the 385.991 s command and has no measured Mac-turn pair. Its prepared source fingerprint is `03f0051a2f31d30a2e3abcdd21fb96cfcd9ce52163dd8ee73e1d34f716b8fd19`, differing from Mac despite the same saved source. These are actual observations, not an eligible parity result or a complete warm-run comparison. The corresponding eligible 1.10 budget would be 247.0941 s; no speed-parity win is claimed.

ROOT independently verified the final live image against Cursor's receipt, healthy Housekeeper, the same one admitted torrent/storage figures and zero requested deletions. All other 15 container identities, image IDs, start times and running states matched Mac's after-state. Final mirror audit/pull/exact review/re-audit passed: only release identity fields changed; all private and other release fields stayed identical. The 30-second transfer target remains unmet. The accepted routing tradeoff does not by itself explain this throughput.

The runtime-only packing change above implements the delivery boundary through the same upload owner. This earlier comparison retains its original program scope, source fingerprints and cache conditions.


<details>
<summary>All 25 phases in the earlier fresh-compilation comparison</summary>

All phases returned `ok`; these durations are included in their whole-command clocks.

| Phase | Mac seconds | Cursor seconds |
| --- | ---: | ---: |
| resolve_current_release | 0.135 | 0.375 |
| snapshot_running_services | 2.395 | 6.579 |
| package_release | 0.752 | 1.004 |
| build_images | 200.021 | 101.141 |
| mirror_push | 0.653 | 0.830 |
| prepare_ticket_permissions | 0.353 | 1.243 |
| prepare_host | 0.940 | 1.929 |
| install_config_tools | 4.546 | 0.730 |
| upload_release | 3.604 | 239.731 |
| install_meshcentral_cert_runtime | 0.007 | 0.004 |
| adopt_tiny_vless | 0.006 | 0.003 |
| render_tunnels | 0.385 | 0.768 |
| prepare_jellyfin | 0.007 | 0.004 |
| prepare_compose | 0.574 | 0.893 |
| load_images | 0.964 | 1.341 |
| prepare_qbittorrent | 0.006 | 0.004 |
| activate_services | 1.543 | 2.150 |
| stabilize_limits | 1.502 | 1.892 |
| restart_tiny_vless | 0.006 | 0.004 |
| bootstrap_jellyfin | 0.006 | 0.003 |
| publish_qbittorrent | 0.006 | 0.003 |
| publish_jellyfin | 0.005 | 0.004 |
| validate_release | 4.297 | 7.378 |
| commit_tiny_vless | 0.007 | 0.004 |
| post_deploy_maintenance | 0.582 | 1.804 |

</details>

### Earlier compressed observations

Source `77bc94c67fdd152fce38ad4f0a1ac908a89f678e`: both real compressed standard deployments passed with exit 0 and all 25 phases successful. Both actual observations are preserved below; their inputs/caches do not establish eligible parity.

| Earlier measured operation | Mac | Cursor | Target/status |
| --- | ---: | ---: | --- |
| Whole compressed standard Housekeeper deployment | **86.241** | **262.246** | An eligible Mac pair would set a **<=94.8651 s** cloud limit; these source/cache conditions are not eligible. No parity win. |
| Included local artifact generation | 65.839 | 2.640 | Mac compiled; Cursor's Docker layers were all cached. No compiler-speed comparison. |
| Included compressed release upload | 3.802 | **230.154** | Cursor transferred **19,304,286 bytes**. The **41 MB in under 30 s** cloud requirement remains unmet. |
| Included server image admission | 0.924 | 1.292 | Measured included phases. |
| Included activation | 1.312 | 1.605 | Measured included phases. |
| Included standard validation | 4.460 | 7.394 | Measured included phases. |
| Included maintenance | 0.690 | 0.561 | Measured included phases. |

Mac retained its existing default Colima/build caches without prewarm or pruning. The native-tools build compiled in 45.39 s with three cached steps; Housekeeper compiled in 14.14 s with four cached steps. Both compiler clocks are included in artifact generation. The verified image archive was **6,045,799 bytes**. The original complete uploaded bundle's byte length and hash were not retained after normal cleanup, so the image archive size cannot qualify a 41 MB whole-bundle transfer. No repack or redeployment was performed to fill that missing metadata.

The saved Git commit matches, but the consumed public-source fingerprints differ: Mac `991a7bc2...66f68ebc`, Cursor `ea56740bcb5273a449b8fc014a7b9f59dfc49605c88c83c5cabfbc8ae177163b`. Exact consumed-input equivalence is not established, and the cache classes also differ. These are qualification failures for a parity claim, not failed deployments.

The earlier raw Cursor upload was **40,898,560 bytes / 469.316 s**; the compressed upload was **19,304,286 bytes / 230.154 s**. Effective payload per included upload-phase second remains about **84 kB/s compressed versus 87 kB/s raw**. These phase rates include packaging/verification and are not isolated wire-throughput measurements. Compression reduced the payload; it did not fix the slow cloud transfer connection.

Cursor completed its two-file metadata closure with clean audit/pull/re-audit and returned runtime ownership to ROOT. A separate independent read after owner completion closed the count acceptance: **1 admitted, 0 waiting, 0 rejected and 0 deletions**. Reported used bytes remained **7,990,878,208** and reserved bytes **7,980,083,113**. The 15 other container identities matched the Mac comparison; Satiksme analyzer health improved from unhealthy to healthy.

| Final bounded diagnostic | Actual measured result | Classification |
| --- | --- | --- |
| Raw neutral-byte SSH probe, compression disabled | Intended 40,898,560 bytes; terminal **124 after 45.002 s** at the 45-second bound; sender wrote **6,291,456 bytes** into the SSH connection | Did not complete the stream in under 30 s. Receiver count is **unavailable**: sender-written bytes are not confirmed received bytes, and no full-stream throughput is claimed. |
| Connection/server observation | Direct peer observed before and during the probe; read-only server inspection found no rate or CPU cap | The 50-second observation missed the active window; RTT/window remain unknown. No absolute geographic or single-cause explanation is proved. |

The user accepts the San Jose-Riga routing tradeoff. This acceptance does not change the targets: **the 30-second transfer and eligible parity goals remain unmet**. The diagnostic did not repeat deployment or change source, and no new configuration change follows from this timing record.

| Latest real production journey | Actual measured time | What it proves |
| --- | ---: | --- |
| Public Open latest, admission to final result | 10.379219 | ROOT-observed real successful production flow. Provider origin is not paired with a Mac/cloud timing baseline. |
| Subsequent user registration | 4.538 | ROOT-observed real successful production registration. Not a provider-paired phone benchmark. |

## Provider proof and gaps

| Provider/operation | Actual measured evidence | Gap |
| --- | --- | --- |
| Codex standalone Satiksme Make build on `d1171b31` | **359.363928231 s, Make exit 0**; five cache hits and real Go/Rust compilation | Successful local image/artifact capability; outer command-tool status 1 remains unexplained. Default `unknown`/`nogit` metadata, no canonical receipt or paired comparator. |
| Codex artifact-only generation | 217.497359 s; source after `ae9`, mixed cache | Build-only proof; no eligible current Mac pair. |
| Codex server delivery | Stopped by the managed network-policy owner | Normal supported delivery access is unavailable; no deployment time or completed parity is claimed. |
| Codex Satiksme build on `ec06722d` | 84.936 s, exit 102; one cached step and fresh base downloads | Builder storage exhausted at `COPY workloads/shared-web`. The apt stage passed; Go download was cancelled and Cargo was not reached. No completed image or runtime certificate-file check. |
| Codex Tuvuma build on `ec06722d` | Not attempted | The bounded pass stopped on the preceding storage failure. No timing is invented. |

The d117 standalone build ran **12:04:26.675219392-12:10:26.051476792 UTC** on approved public staging without server access. Its Linux amd64 image measured **160,924,112 bytes**; isolated inspection exited 0 for six executables, readable CA bundle and temporary-secret absence. The enclosing command tools reported exit 1 for build and inspection, although retained wrappers ended with captured status 0 and no failed step or termination trace explained the outer statuses. No rerun occurred. Sessions terminated with automatic container removal; background processes and owned staging/helper/CID were absent, while the image and shared caches were preserved. This is successful build/artifact proof with an enclosing-status caveat, not a clean canonical deployment.

The first d117 canonical-preparation attempt started no build: the retained temporary driver/native validator was absent and its path needed unavailable server runtime metadata. It was not a compiler failure. Assistant turns of **239.978 s** for preparation, **1003.756 s** for the build task and **110.506 s** for diagnosis are separate from the measured Make command and have no Mac pair.

The earlier failed managed build used the offered local Docker builder with `vfs`.
Its owned contexts were removed; no probe images or containers existed, and
shared caches were preserved. Source checks for the seven build recipes and
three developer callers passed. The later standalone build above proves
compiler/artifact capability; canonical deployment acceptance remains open.

Before cleanup, the live read-only Codex diagnostic found Docker **28.4 / API 1.51**, with `vfs` at `/var/lib/docker` on the root overlay. That filesystem reported **0 available bytes**, total **33,770,192,896**, used **32,827,494,400**, and **1,483,190 free inodes**. The visible Docker inventory contained one 4.421 MB image and 53 build-cache entries totaling 385.6 MB; it does not explain all root-filesystem usage. No supported capacity or driver control was offered. That diagnostic attempted no build, prune, setting change or connection; the 84.936 s / exit 102 failed build remains a failure.

The subsequent bounded cleanup first removed one proven Go source-COPY cache leaf, reclaiming **922,972,160 physical bytes**, then exactly eight further proven source-COPY leaves, reclaiming **12,869,017,600 physical bytes**. Across the eight-leaf step, task-available space rose **130,908,160 to 12,999,925,760 bytes**, physical free space **1,865,670,656 to 14,734,688,256 bytes**, and cache inventory changed **52 to 44 entries / 385,543,697 to 383,629,080 logical bytes**. All other cache/image identities and base/toolchain/WORKDIR parents were preserved. Capacity was recovered; the subsequent d117 standalone build passed, while the original failed build remains unchanged.

<details>
<summary>Eight-leaf cleanup clocks</summary>

The eight prune executions took 0.629/0.492/0.593/0.553/0.638/0.441/0.401/0.414 s, summing to **4.161 s**. This is their execution time, not a whole development/build clock. The enclosing **743.768 s** assistant turn included diagnostic/review time, has no Mac pair and is not a build time.

</details>

The existing authorized server destination `192.0.2.1:22` still had **zero TCP domain/IP-range grants**, and no destination-grant tool was offered. Deployment requires provider review of the existing `192.0.2.1/32` destination and a replacement environment carrying that supported grant. Recovered disk capacity, Docker API compatibility and private-network enrollment do not establish TCP deployment access.

## Historical development checks

S = single observed run; M = retained median of five historical observations. These are the latest recorded per-profile values in the inspected consolidated table, not a new run at source `77bc94c`.

| Complete check | Mac | Cursor | Recorded qualification |
| --- | ---: | ---: | --- |
| Housekeeper | 5.610 M | 5.435 M | Historical matching warm source sets; no compilation in the retained Mac set. |
| Train | 76.407 S | 76.278 M | Later published-source Mac pass versus retained Cursor set. |
| Satiksme | 10.783229208 S | 4.387 M | Mac `10cbe357`; retained Cursor set; cache/audit differences. |
| Logging | 17.979 M | 13.602 M | Historical matching sets, passed. |
| Automation | 91.290 S | 38.809 S | Added-work checks, passed; latest Cursor source set `97dd37c`. |
| Tuvuma | 41.798 S | 50.764 S | Published Make change, passed. |
| Ticket | 135.267 M | 116.991 M | Retained Mac reference versus revised published implementation. |
| Infrastructure | 138.648 S | 243.125 S | Platform and transient desktop-process qualification. |
| Pixel Android | 130.331 S | 188.304 S | `97dd37c`; normal caches; cloud Java cleanup completed outside the clock. |
| Pixel runtime | 371.766 M | 304.843 S | Mac/Linux perform different platform checks. |
| Pixel access | 39.882 M | 35.733 S | Source checks, separate from physical-phone access. |
| Pixel tools | 83.672 M | 60.815 M | Historical matching sets, passed. |
| Ticket web | 31.578 S | 43.145 S | `97dd37c`; 108 tests and browser flows. |
| Shared web, separate earlier check | 0.102 S | 0.397 S | Complete Bash/environment/Node invocation; not its nested TAP clock. |

The latest seven Cursor source singles and two Mac source singles in the original table used `97dd37c`. Older retained matching medians have their own source/cache epochs. The historical Housekeeper, Logging and Pixel-tools pairs numerically meet the current 1.10 rule at their recorded scope; no current-source equivalence was established by this synthesis. Other rows are qualified observations, not automatic current parity acceptance.

## Historical setup, Git and access

| Operation | Mac | Cursor | Boundary/result |
| --- | ---: | ---: | --- |
| Normal full setup | 31.705841917 | 45.863 | Passed; already installed tools and existing caches. |
| Fresh Cursor workspace setup | Not applicable | 51.075 | Passed; reused provider snapshot/toolchain, not blank Linux. |
| Submit to first cloud command | Not applicable | Approx. 39.633 | Observed UTC interval includes scheduling/thinking; clock offset unmeasured. |
| Submit to startup-script completion | Not applicable | Approx. 12.442 | Nested startup interval, not a cold toolchain clock. |
| Useful real Git publication | 3.785 Train; 4.246 Satiksme; 3.898247167 Ticket | 2.095 | Passed; different useful real commits; not isolated edit/clone/push throughput. |
| Git helper fixtures, earlier sample | 18.235 | 4.648 | Passed; synthetic local Git repositories, separate from real GitHub publication. |
| Server connection/authentication, older paired sample | 1.114490083 | 5.714 | Passed; Mac direct SSH versus Cursor's repository Tailscale route. |
| Server connection/authentication, later Cursor observation | No matching later Mac clock | 6.143 | ROOT-inspected later cloud observation; separate epoch. |
| Phone connection/authentication | 0.435038334 | 5.680 | Passed; distinct native access routes. |

## Historical local artifact generation and Housekeeper delivery

These earlier values come from the two inspected local deployment receipts and ROOT's actual Cursor/Codex receipts. Each source/cache label belongs to that observation; no slow or failed observation has been replaced. The current compressed comparison is above.

| Whole operation | Mac | Cursor | Codex | Qualification |
| --- | ---: | ---: | ---: | --- |
| Housekeeper standard deployment, first local-artifact proof | 136.96378545789048 | No paired run at this epoch | No paired run | Mac `fcb17745`; warm/mixed conditions; passed. |
| Housekeeper standard deployment, first persistent-cache fill | 455.5354017079808 | No paired run at this epoch | No paired run | Mac `93e42962`; first dependency-cache fill; passed, no prewarm. |
| Housekeeper standard deployment, later raw-archive cloud proof | No paired Mac run at this epoch | 587.038691 | Deployment blocked | Cursor `ef22b743`; mixed caches; passed; raw archive 40,898,560 bytes. Codex managed network policy prevents delivery. |
| Housekeeper failed cloud attempt before building | Not applicable | 27.586034, failed | Not applicable | Fresh-checkout metadata permissions stopped packaging; no build result. |
| Artifact-only localapp command | Separate command unmeasured; deployment phases below have different boundaries | 177.252 | 217.497359 | Cursor `93e42962`, cold; Codex source after `ae9`, mixed cache. Both are build-only evidence, not deployment. |
| Save phase inside artifact-only command | Separate phase unmeasured | 3.737 | 0.096 | Nested measured phases; do not compare these as whole generation clocks. |

| Included deployment phase | Mac `fcb17745` | Mac `93e42962`, cache fill | Cursor `ef22b743`, mixed |
| --- | ---: | ---: | ---: |
| Local artifact generation | 45.552 | 403.465 | 83.934 |
| Release upload, including its existing packaging/verification boundary | 7.805 | 9.098 | 469.316 |
| Server image admission | 1.543 | 1.479 | 1.438 |
| Activation | 1.818 | 1.755 | 1.622 |
| Standard validation | 35.932 | 8.512 | 7.208 |
| Maintenance | 10.653 | 1.169 | 1.887 |

These phase values are included in their respective whole deployments. Their different source/cache conditions prevent an eligible current cloud/Mac ratio. Upload is the largest measured phase of the raw-archive Cursor deployment; this does not assign a network or hardware cause.

## Historical server and database operations

| Operation | Mac | Cursor | Qualification/result |
| --- | ---: | ---: | --- |
| Standard Ticket deployment | 219.177070958 | 512.596862729 | Passed; different release/cache epochs; all 24 phases passed. |
| Satiksme standard deployment | 227.254872834 | 648.319 | Passed; older Cursor epoch, including server compilation in that historical design. |
| Train standard deployment | 200.127842041 | 133.05, failed | Mac passed; older cloud attempt stopped before upload/build/restart. |
| Housekeeper fast deployment | 41.852 | 96.911 | Historical matching code/public inputs/package/six-cache-line whole-command trial; passed. |
| Targeted standard validation | 4.518 | 21.846 | Same historical matched trial; passed. |
| Targeted full validation | 6.169 | 34.403 | Same historical matched trial; passed. |
| Whole-host full validation | 207.052 | 340.125 | Same historical matched trial; passed. |
| Isolated durable-report query | 1.180 | 1.848 | Passed; separate read-only queries. |
| Clean pre-deployment mirror audit | 0.966453125 | 7.517 | Mac `97dd37c` and older clean Cursor audit; different epochs. |
| Post-deployment mirror audit, expected drift | 0.851463708 | 6.328 | Exit 3 is expected release-record drift, not a clean-state timing. |
| Guarded mirror pull | 0.598130875 | 6.391 | Passed. |
| Clean mirror re-audit | 0.477272583 | 6.359 | Passed. |
| Server keyboard-container check | 22.417 | 22.006 | Passed; different image-acquisition/cache conditions. |
| Full staged server-container route | 65.418 | 39.935 | Command passed; cloud's separate successful cleanup took 5.625 after initial cleanup failure. |
| Disposable database publish/read/delete | 7.951 | 7.250 | Passed and cleaned; preparation/clock boundaries differ. |
| Housekeeper development on server, obsolete execution design | 384.532251209 | 69.579, failed | Mac included first development-image build; cloud stopped before source receive/setup/checks. Server compilation is outside the current requested boundary. |
| Server-development cleanup confirmation | 0.450 | 7.028 | Passed; no owned development tasks/containers, lock free. |
| Full 13-profile server-development aggregate | Incomplete; no aggregate clock | Incomplete; no aggregate clock | The representative durations above do not establish an aggregate. Not a new requirement under the receive/run-only server boundary. |
| Android development on server | Capacity blocked; no complete-operation clock | Capacity blocked; no complete-operation clock | Historical server capacity was below the unchanged admission threshold. Android generation belongs on the active machine now. |
| Server-to-phone installation route | Authority/provisioning blocked; no deployment clock | Prerequisite inspection 6.586543; deployment blocked | Reachability alone did not establish provisioning or installation authority. |
| Configuration-only deployment / rollback / destructive maintenance | No live timed receipt | No live timed receipt | Exposed owners/fixtures do not supply a measured real operation; no unnecessary production mutation was performed. |

Under the current 1.10 rule, the eligible historical fast-deployment budget is 46.0372 s, standard validation 4.9698 s, targeted full validation 6.7859 s, and whole-host validation 227.7572 s. Their recorded Cursor values exceed those historical budgets. These are historical route results, not a verdict on the current compressed implementation.

## Historical Android, phone and viewing measurements

| Operation | Mac | Cursor | Qualification/result |
| --- | ---: | ---: | --- |
| Production-signed standard Android build | 74.92527625 | 92.052 | Passed; same source `97dd37c`; production signer; normal caches. |
| Passive installed-app proof before update | 6.616861625 | 100.553 | Passed; cloud includes fetched copy/asset presence, Mac checks asset equality. |
| Standard phone validation without installation | 24.751029459 | 83.182 | Passed; no install or force-stop; scoped identity/health qualification. |
| Actual phone deployment/app installation | 44.27945325 | 174.870 | Passed; exactly one installation each, different APK/epoch. |
| Installation phase inside deployment | 8.653 | 100.223 | Nested phases, not extra workflow steps. |
| Independent installed bytes/signer/assets proof | 4.456574875 | 58.013 | Passed at each installed artifact's epoch. |
| Post-install standard validation | 14.324955667 | 38.932 | Passed; no rebuild or second installation; different APK/epoch. |
| Separate phone health observation | 10.757, nested in earlier pre-install validation | 7.730 | Different scopes and epochs. |
| Separate preferences/preservation observation | Mac's separate preferences clock not recorded | 8.882; separate post-install preservation 8.833 | Passed; no combined or private-record total synthesized. |
| Data/journal preservation after installation | 1.833 | Passed inside retained proof; separate duration not recorded | Preserve the recorded boundary rather than substitute a neighboring query clock. |
| Fresh phone admission observation | 1.835 | Included in earlier deployment; separate duration not recorded | Different clock boundaries. |
| Read-only durable phone admission | 5.569 | 3.502 | Passed; different query scopes/epochs. |
| Authenticated fresh live viewing | 0.594 | 4.546057 | Passed; Mac warm existing Brave versus cloud fresh private browser. |
| Initial Mac navigation to ready observation | 25.468 upper bound | Fresh browser whole probe 4.546057 above | Mac includes observation/tool gap; not exact page-load latency. |

The historical same-code/task-count signed-build sample remains 69.656 s Mac / 79.001 s Cursor, with 22 executed and 71 up-to-date Gradle tasks on each route but different embedded provenance. That observed ratio is above 1.10; it is neither an identical-APK claim nor a replacement for the later `97dd37c` values.

No private ticket identity, date, code, screenshot, account data, journal content, database identity or credential value is included.

## Retained failures and genuine missing measurements

- The cloud packaging failure remains 27.586034 s above. The old Mac installed-app reference failed in 0.7467205 s before its corrected 6.616861625 s proof; failure is not zero-time success.
- Earlier bounded Android capacity attempts remain failures: 32.814 s setup/permission failure; 219.216260941 s observer/setup failure; 361.2372747170011 s attempt with an actual OOM kill. The last contained setup 248.502 s and check 112.735 s. These are private cloud capacity experiments, not completed server Android development or current speed references.
- Earlier `77bc94c` compressed deployments and independent one-torrent acceptance completed, but their differing public-source fingerprints/cache classes prevent parity comparison. The current d117 fully cached pair is eligible and misses the 1.10 limit; its 2,016,855-byte / 28.771 s cloud upload does not prove the 41 MB transfer target. The older `59c9547a` Cursor upload length remains unavailable. Codex's standalone build passed with the unexplained enclosing-status caveat; canonical managed TCP delivery remains externally blocked.
- No complete timed develop -> useful publish -> artifact generation -> deployment -> normal handover journey exists. No aggregate is inferred by adding overlapping rows. A truly cold provider workspace/toolchain comparison and an isolated real Git push clock are also absent; the observed snapshot startup and useful publication clocks remain valid at their stated scope.

The remaining entries are evidence limits, not instructions to repeat benchmarks. The user accepts the routing tradeoff. Other artifact-family deployments and a complete useful journey remain unmeasured as current eligible provider/Mac pairs. Codex delivery still requires supported normal network access. A ten-file payload reduction remains pending; at the observed remaining clocks, removing the entire 28.771 s upload leaves **32.388 s**, already above the **26.7366561 s** limit, so payload reduction alone would not achieve parity.

## Procedure, records and history

Use [Cloud development](CLOUD_DEVELOPMENT.md) for the build/deploy procedure and
[deployment timing](DEPLOYMENT_TIMING_LOG.md) for its canonical private records.
The earlier completed Mac/Cursor runs have a successful finished record and all 25
successful phase records in operational logging. The reporter clock starts
inside the deployment script; the larger whole-command clocks above include
access preparation and cleanup.

The [October 7 snapshot](https://github.com/ropepop/ops/blob/77bc94c67fdd152fce38ad4f0a1ac908a89f678e/docs/runbooks/CLOUD_UNIFIED_TRIAL.md)
retains earlier failures, source handover, provider diagnostics, lifecycle and
recovery evidence. The older [full ledger](https://github.com/ropepop/ops/blob/12fc129186241d23ca1ac90ef4d3537d27b4a680/docs/runbooks/CLOUD_UNIFIED_TRIAL.md)
retains the original detailed receipts.

The last recorded support case is `16533296`; the snapshot contains its exact
references. The accepted Codex key was last observed October 6 with a January 3,
2027 expiry. Neither support progress nor that expiry was refreshed in this pass.
Keep permanent-device expiry and the existing signing, data and recovery guards.
