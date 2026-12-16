"""Sample a real filter test process after GPU submission, cancellation, retry and close."""
import argparse
import json
import os
from pathlib import Path
import subprocess

from process_memory import process_kib
from session_lifetime import windows_gpu_kib


def measure(executable, backend):
    stages = ("before-open", "warm", "submitted", "drained-one", "drained-eight", "recovered", "closed")
    case = "compute::tests::repeated_post_submission_cancellation_recovers_the_same_pixels"
    args = [executable, case, "--exact", "--ignored", "--nocapture", "--test-threads=1"]
    env = dict(os.environ, WGPU_BACKEND=backend, MC_FILTER_MEMORY_CHECKPOINTS="1")
    samples = {}
    adapter = None
    transcript = []
    with subprocess.Popen(args, env=env, text=True, stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                          stderr=subprocess.STDOUT) as child:
        for line in child.stdout:
            transcript.append(line)
            if "gpu-cancel-adapter " in line:
                adapter = line.partition("gpu-cancel-adapter ")[2].strip()
            if "gpu-checkpoint " in line:
                stage = line.partition("gpu-checkpoint ")[2].strip()
                samples[stage] = {"processKiB": process_kib(child.pid), "gpuKiB": windows_gpu_kib(child.pid)}
                child.stdin.write("\n")
                child.stdin.flush()
        if child.wait() or tuple(samples) != stages or not adapter or adapter.split(" / ")[0].lower() != backend:
            raise RuntimeError("Filter cancellation replay did not complete on the requested backend\n" + "".join(transcript))
    return {"backend": backend, "adapter": adapter, "cancelledSubmissions": 8, "retryMatched": True, "stages": samples}


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("test_executable", type=Path)
    parser.add_argument("backend", choices=("dx12", "vulkan"))
    args = parser.parse_args()
    if os.name != "nt":
        parser.error("WDDM counters require Windows")
    print(json.dumps(measure(args.test_executable.resolve(strict=True), args.backend), indent=2))
