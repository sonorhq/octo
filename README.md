# sonorhq/octo: wire samples

Octo's wire samples for Sonor's client tests. Each file is the reply the Octo builders write for a
fixed, made-up input, so Sonor's tests run against Octo's real bytes.

The `wire-samples` branch is rebuilt every day from upstream
[winters27/octo](https://github.com/winters27/octo) `main`. Only the output is committed there,
as `samples: octo <sha7>`. `index.json` names the upstream commit, every sample, and the
endpoints that could not be sampled (`missing`).

This branch, `sonor` (the default), holds only what builds the samples: the test module
`patch/sonor_wire_samples_tests.rs`, `patch/apply.sh` (which copies it into an Octo checkout and
adds it to `mod.rs`), and `.github/workflows/wire-samples.yml`. It never carries upstream code.
The `main` branch is upstream's copy and is not used.

Raw index, pinned by commit when Sonor reads it:
`https://raw.githubusercontent.com/sonorhq/octo/wire-samples/index.json`

Octo is licensed under GPL-3.0 (see `LICENSE`), as upstream.
