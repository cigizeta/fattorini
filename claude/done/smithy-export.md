# A hidden `smithy export`: a running attempt's latest round as a `.nnue`

**Status:** decided and written 2026-12-03 (the developer: "When the loss is small enough, you
instruct me to export the network. You may implement a hidden export command"). Tests and clippy
clean the same day, committed and pushed (the developer), with three older clippy warnings fixed
beside it. Not yet run on a real attempt.

## Why

An attempt exports its candidates only at the end of its training, while the engine's speed work
(network-simplification-engine-3d-implementation.md: "the network about 30%, its levers waiting for
a candidate") needs real weights: the first layer's zero fractions, quantization drift, a realistic
search tree. A network part of the way through training has real weights, good enough for speed
readings, though not for duels. The open question in TODO.md (2026-12-03, item 1), a command
exporting one checkpoint, is answered by this.

## The command

```
bin/smithy export <run dir> <output.nnue>
```

- `<run dir>` is a lambda's directory, `.../attempt-<n>/gen-<g>/lambda-polyline`, the one holding
  `history.tsv` and `checkpoints/`.
- **The checkpoint:** the latest in `checkpoints/`, which is always the last finished round's. Training
  keeps it until the end of the next round (`keep_steps`), so it never vanishes under a read
  that starts promptly. If the read happens to fall on the moment it is written or deleted,
  the command fails with a message to run it again.
- **The config:** the attempt's frozen `config.yaml`, two levels up, through smithy's own `load_config`.
- **The output:** written through the same `write_engine_network` as every candidate, under a
  `.partial` name and then renamed into place. On the CPU, so it does not compete with the training
  on the GPU beyond a few seconds of one core.
- One line printed: the step, its test loss from `history.tsv`, and the path written.
- **Hidden:** in no usage line, like `batch-rows` and `material`. Nothing in the attempt changes:
  it reads only, and writes only the given output.

## Not done

No choice of a step: only the latest round's checkpoint exists, besides the candidates, which are
exported at the end anyway. No page button.
