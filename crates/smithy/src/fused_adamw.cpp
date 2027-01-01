// libtorch's fused AdamW, for `fused_adamw.rs`: one call to `at::_fused_adamw_`, which `tch` does not
// bind (its generator skips every `_fused_*` operation). If it ever does, this file can go.
//
// No state and no logic here: Rust owns the tensors, the step count and the hyperparameters. Compiled by
// smithy's `build.rs` against the headers of the libtorch smithy links.

#include <ATen/ATen.h>

#include <cstddef>
#include <exception>
#include <string>
#include <vector>

namespace {

// Handles to the same tensors, not copies of their data: what the operation writes, the caller sees.
std::vector<at::Tensor> handles(const at::Tensor* const* tensors, std::size_t count) {
    std::vector<at::Tensor> list;
    list.reserve(count);
    for (std::size_t i = 0; i < count; ++i) {
        list.push_back(*tensors[i]);
    }
    return list;
}

}  // namespace

// One AdamW update, in place, of `count` parameters and their moments; each list holds `count`
// pointers. `step_count` is a scalar tensor, only read, shared by every parameter.
//
// Returns null, or what went wrong: an exception must never unwind into Rust. The text stays valid
// until this thread's next failure.
extern "C" const char* smithy_fused_adamw(
    const at::Tensor* const* params,
    const at::Tensor* const* grads,
    const at::Tensor* const* exp_avgs,
    const at::Tensor* const* exp_avg_sqs,
    const at::Tensor* step_count,
    std::size_t count,
    double lr,
    double beta1,
    double beta2,
    double weight_decay,
    double eps) noexcept {
    thread_local std::string message;
    try {
        const std::vector<at::Tensor> steps(count, *step_count);
        // No amsgrad, so its list of maxima is empty.
        at::_fused_adamw_(
            handles(params, count), handles(grads, count), handles(exp_avgs, count), handles(exp_avg_sqs, count),
            at::TensorList(), steps,
            lr, beta1, beta2, weight_decay, eps,
            /*amsgrad=*/false, /*maximize=*/false);
        return nullptr;
    } catch (const std::exception& error) {
        message = error.what();
    } catch (...) {
        message = "an exception of an unknown type";
    }
    return message.c_str();
}
