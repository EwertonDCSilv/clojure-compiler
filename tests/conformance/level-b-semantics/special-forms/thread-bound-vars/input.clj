(def ^:dynamic *state* :root)
(def ^:dynamic *other* :other-root)

(prn (thread-bound?) (thread-bound? #'*state*) *state*)
(binding [*state* nil *other* *state*]
  (prn (thread-bound? #'*state* #'*other*) *state* *other*)
  (prn (set! *state* :outer) *state*)
  (try
    (with-bindings {#'*state* :nested}
      (prn (thread-bound? #'*state*) (set! *state* :changed) @#'*state*)
      (throw (ex-info "exit" {})))
    (catch Exception _ nil))
  (prn (thread-bound? #'*state*) *state*))
(prn (thread-bound? #'*state*) *state*)
(prn (try (set! *state* :outside) (catch IllegalStateException _ :outside)))
(prn *state*)
