;; Compiler Vars read and set! while a macro expands (#1223), as gloss and
;; camel-snake-kebab do in the helper namespaces their macros load.
(defmacro reflection-flag []
  (set! *warn-on-reflection* true)
  [*warn-on-reflection* (boolean *unchecked-math*) *assert*])

(defmacro unchecked-flag []
  (let [before *unchecked-math*]
    (set! *unchecked-math* :warn-on-boxed)
    [before *unchecked-math*]))

(defmacro assert-flag []
  (set! *assert* false)
  (let [after *assert*]
    (set! *assert* true)
    after))

(def ^:dynamic *depth* 0)

(defmacro root-set-fails []
  (try
    (set! *depth* 1)
    :changed
    (catch Exception e (ex-message e))))

(defmacro bound-set-works []
  (binding [*depth* 1]
    (set! *depth* 2)
    *depth*))

(prn (reflection-flag))
(prn (unchecked-flag))
(prn (assert-flag))
(prn (root-set-fails))
(prn (bound-set-works) *depth*)
