"""libtorch's fused AdamW as a TorchScript module, for `fused_adamw.rs`.

Run by smithy's `build.rs` with the `.fattorini` venv's Python, which writes the compiled module to the
path given; `smithy.exe` embeds it and runs it through libtorch alone, with no Python at run time.
TorchScript compiles from source, so this must stay a file of its own.
"""

import sys
from typing import List

import torch


class FusedAdamW(torch.nn.Module):
    def forward(
        self,
        params: List[torch.Tensor],
        grads: List[torch.Tensor],
        exp_avgs: List[torch.Tensor],
        exp_avg_sqs: List[torch.Tensor],
        steps: List[torch.Tensor],
        lr: float,
        beta1: float,
        beta2: float,
        weight_decay: float,
        eps: float,
    ) -> None:
        # In place on `params`, `exp_avgs` and `exp_avg_sqs`; `steps` only read; no amsgrad, so its
        # list is empty.
        torch._fused_adamw_(
            params, grads, exp_avgs, exp_avg_sqs, [], steps,
            lr=lr, beta1=beta1, beta2=beta2, weight_decay=weight_decay, eps=eps,
            amsgrad=False, maximize=False,
        )


if __name__ == "__main__":
    torch.jit.script(FusedAdamW()).save(sys.argv[1])
