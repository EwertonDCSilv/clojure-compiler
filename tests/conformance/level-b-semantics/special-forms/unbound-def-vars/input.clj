(def ^:dynamic *argument*)
(def ^:dynamic *nil-root* nil)
(prn (bound?) (bound? #'*argument*) (bound? #'*nil-root*))
(prn (identical? #'*argument* #'*argument*))
(binding [*argument* nil]
  (prn (bound? #'*argument*) (nil? *argument*)))
(prn (bound? #'*argument*))
(try
  (binding [*argument* :temporary]
    (throw (ex-info "done" {})))
  (catch Exception _ nil))
(prn (bound? #'*argument*))
(def ^:dynamic *argument* :root)
(prn (bound? #'*argument* #'*nil-root*) *argument*)
(def ^:dynamic *argument*)
(prn (bound? #'*argument*) *argument*)
