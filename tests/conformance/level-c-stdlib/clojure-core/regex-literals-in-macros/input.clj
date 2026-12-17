;; Regex literals passed through user macros keep their own pattern (#981).
(ns main)

(defmacro wrap [& body] `(fn [] ~@body))
(defmacro same [x] x)
(defmacro twice [x] `[~x ~x])
(defmacro quoted [x] `(quote ~x))

(defn pattern-strs [xs] (mapv str xs))

(prn (pattern-strs ((wrap [#"AAA" #"BBB" #"CCC"]))))
(prn (pattern-strs (same [#"DDD" #"EEE"])))
(prn (mapv #(re-find % "xEEEx") (same [#"DDD" #"EEE"])))
(let [[a b] (twice #"tw+")]
  (prn (str a) (str b) (re-find b "atwwb")))
(prn (pattern-strs (quoted [#"qa" #"qb"])))
(prn (pattern-strs (same '[#"qc" #"qd"])))
(prn (re-matches (same #"d+") "ddd") (re-matches (same #"e+") "eee"))
(defmacro try-msg [re & body]
  `(try ~@body (catch Exception e# (boolean (re-find ~re (ex-message e#))))))
(prn (try-msg #"first" (throw (ex-info "first failure" {})))
     (try-msg #"second" (throw (ex-info "second failure" {}))))
(prn (try-msg #"one" (throw (ex-info "one" {}))) (try-msg #"two" (throw (ex-info "two" {}))))
(prn (str (same #"zz")) (str (same #"yy")))
(prn (map str (for [f [(fn [] (same #"r1")) (fn [] (same #"r2"))]] (f))))
