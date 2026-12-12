"""Runs a command several times, reporting the median wall time and the peak resident memory of the slowest child"""
import resource, statistics, subprocess, sys, time

runs = int(sys.argv[1])
command = sys.argv[2:]
times, peaks = [], []
for _ in range(runs):
    before = resource.getrusage(resource.RUSAGE_CHILDREN).ru_maxrss
    started = time.perf_counter()
    completed = subprocess.run(command, stdout=subprocess.DEVNULL, stderr=subprocess.PIPE)
    times.append(time.perf_counter() - started)
    peaks.append(resource.getrusage(resource.RUSAGE_CHILDREN).ru_maxrss)
print(f"median {statistics.median(times)*1000:.1f} ms  min {min(times)*1000:.1f} ms  max {max(times)*1000:.1f} ms  peak RSS {max(peaks)/1024:.1f} MB  exit {completed.returncode}")
if completed.returncode not in (0, 1): print(completed.stderr.decode()[-500:])
