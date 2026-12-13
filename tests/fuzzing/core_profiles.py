"""Fixed, versioned core program contexts for generated integer expressions."""

PROFILE_VERSION = 1
FAMILIES = ("closure", "macro", "protocol", "dispatch", "composition")
DISPATCH_PREAMBLE = (
    "(defprotocol FuzzValue (fuzz-value [this]))\n"
    "(defrecord FuzzBox [value])\n"
    "(extend-type FuzzBox FuzzValue (fuzz-value [this] (:value this)))"
)


def profile_record(case, family):
    """Wrap a replayable integer expression in one tested core construct."""
    source = case["source"]
    expected = case["expected_value"]
    if family == "closure":
        source = f"(let [x {source}] ((fn [y] (+ x y)) 1))"
        expected += 1
    elif family == "macro":
        source = f"(let [x {source}] (cond (zero? x) 19 :else (+ x 3)))"
        expected = 19 if expected == 0 else expected + 3
    elif family == "protocol":
        source = (
            f"(let [r (reify clojure.lang.IReduceInit (reduce [_ f init] (f init {source})))] "
            "(reduce + 0 r))"
        )
    elif family == "dispatch":
        source = f"(fuzz-value (->FuzzBox {source}))"
    elif family == "composition":
        source = f"(transduce (comp (map inc) (take 1)) + 0 [{source} 9])"
        expected += 1
    else:
        raise ValueError(f"perfil de core inválido: {family}")
    record = {
        **case,
        "profile_version": PROFILE_VERSION,
        "core_profile": family,
        "source": source,
        "expected_value": expected,
    }
    if "case_id" in case:
        record["case_id"] = f"core-v{PROFILE_VERSION}-{family}-{case['case_id']}"
    if family == "dispatch":
        record["preamble"] = DISPATCH_PREAMBLE
    return record
