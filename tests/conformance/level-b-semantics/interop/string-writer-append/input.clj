(ns interop.string-writer-append)

;; StringWriter's append of a char, a CharSequence and a CharSequence range,
;; which returns the writer itself, as clojure.data.json writes (#1080).

(let [w (java.io.StringWriter.)]
  (.append w \a)
  (.append w "bc")
  (println (str w) (identical? w (.append w \d)) (str w)))
(let [w (java.io.StringWriter.)]
  (-> w (.append "[") (.append "abcdef" 1 3) (.append \,) (.append (StringBuilder. "sb")) (.append "]"))
  (.append w nil)
  (.append w "xyz" 0 0)
  (println (str w)))
(let [w (java.io.StringWriter.)]
  (.write w "w:")
  (.append w \é)
  (.append w "😀" 0 2)
  (println (str w) (count (str w))))
(defn attempt [f] (try (f) :ok (catch Exception e (.getName (class e)))))
(let [w (java.io.StringWriter.)]
  (println (attempt #(.append w "abc" 2 1)) (attempt #(.append w "abc" 0 4)) (attempt #(.append w "abc" -1 2)) (str w)))
