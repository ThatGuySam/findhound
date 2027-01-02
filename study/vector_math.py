"""Compare exact MiniLM scoring with contiguous and repeated-vector kernels."""
import csv
import hashlib
import os
import sys
import tempfile
import time

from python_cost import resources
from semantic import questions, repo, row


def experiment(out, rounds):
    import store
    store.CHECKOUT = store.ROOT
    import numpy as np
    import vectors

    encode = vectors.encoder()
    probes = {q: encode(q) for q in questions}
    inputs = {}
    sequence = []
    # This generator has at most 282 distinct inputs by construction.
    for i in range(200000):
        r = row(i)
        text = r["title"]+" "+r["text"][:1200]
        if text not in inputs:
            inputs[text] = encode(text).tobytes()
        sequence.append(inputs[text])
    unique = list(dict.fromkeys(sequence))
    if len(unique) < 12:
        raise ValueError("poor fixture diversity")
    cases = [("unique",unique)]+[(str(n),sequence[:n]) for n in (1000,10000,100000,200000)]
    with (out/"math.csv").open("x", buffering=1) as f, resources(out) as stage:
        log = csv.writer(f)
        log.writerow("fixture count distinct block position kernel query ns score_bit_errors top12_position_errors digest".split())
        for case, blobs in cases:
            distinct = len(set(blobs))
            with stage(-2,"pack",case):
                matrix = np.frombuffer(b"".join(blobs),np.float32).reshape(len(blobs),-1)
            if matrix.shape[1] != 384:
                raise ValueError(matrix.shape)

            def scalar(v):
                return np.array([float(v @ np.frombuffer(raw,np.float32)) for raw in blobs],np.float32)

            def reuse(v):
                scores = {}
                answers = []
                for raw in blobs:
                    if raw not in scores:
                        scores[raw] = float(v @ np.frombuffer(raw,np.float32))
                    answers.append(scores[raw])
                return np.array(answers,np.float32)

            def packed(v):
                return np.vecdot(v,matrix)

            def joined(v):
                return np.vecdot(v,np.frombuffer(b"".join(blobs),np.float32).reshape(matrix.shape))

            def gemv(v):
                return matrix @ v

            def original_order(scores):
                return np.argsort(-scores,kind="stable")[:12]

            kernels = [scalar,reuse,packed,joined,gemv]
            reference = {q:scalar(v) for q,v in probes.items()}
            for block in range(-1,rounds):
                for idx,(q,v) in enumerate(probes.items()):
                    expected = reference[q]
                    offset = (block+idx)%len(kernels)
                    for pos, kernel in enumerate(kernels[offset:]+kernels[:offset]):
                        with stage(block,case+"_"+kernel.__name__,q):
                            begin = time.perf_counter_ns()
                            actual = kernel(v)
                            elapsed = time.perf_counter_ns()-begin
                        if actual.shape != expected.shape or actual.dtype != expected.dtype:
                            raise ValueError("score shape or precision")
                        errors = np.count_nonzero(actual.view(np.uint32) != expected.view(np.uint32))
                        changed = np.count_nonzero(original_order(actual) != original_order(expected))
                        log.writerow([case,len(blobs),distinct,block,pos,kernel.__name__,q,elapsed,
                                      errors,changed,hashlib.sha256(actual).hexdigest()])
                        if kernel in [scalar,reuse] and (errors or changed):
                            raise ValueError("exact kernel changed scores")
    print("Disqualify every kernel with any score mismatch, including warmups.")


if __name__ == "__main__":
    label, rounds = sys.argv[1:]
    if not label.isalnum() or int(rounds)<5 or int(rounds)%5:
        raise ValueError("LABEL MULTIPLE_OF_FIVE")
    out = repo/"local/study"/label
    out.mkdir()
    os.chdir(repo/"local/study/minilm")
    with tempfile.TemporaryDirectory(dir=os.environ["TMPDIR"]) as tmp:
        os.environ.clear()
        os.environ.update(HOME=tmp,FINDHOUND_HOME=tmp,TMPDIR=tmp,PATH="/usr/bin:/bin",
                          FINDHOUND_HOST="fixture",OPENBLAS_NUM_THREADS="1")
        experiment(out,int(rounds))
