;; strings.clj — clojure.string/replace for the bootstrap interpreter (#429).
;; Loaded by strings::load_bootstrap and stored under its qualified name.
;; A function replacement receives the match string, or a vector of the match
;; and its groups when the pattern has groups, as clojure.string/replace on
;; the JVM; its result is converted with str.

(fn [s match replacement]
  (let [s (str s)]
    (if (__regex? match)
      (apply str
             (map (fn [segment]
                    (cond
                      (string? segment) segment
                      (string? replacement) (__regex-expand segment replacement)
                      :else (str (replacement (if (= 1 (count segment))
                                                (first segment)
                                                segment)))))
                  (__regex-segments match s)))
      (__string-replace-all s (str match) (str replacement)))))
