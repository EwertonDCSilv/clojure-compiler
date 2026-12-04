(ns java-io-contract
  (:require [clojure.java.io :as io]))

(defn- rejects?
  "Returns true when thunk `f` throws, independently of platform exception types."
  [f]
  (try (f) false (catch Exception _error true)))

(println (nil? (io/as-file nil)))
(println (str (io/as-file "alpha.txt")))
(println (str (io/as-file (io/as-file "alpha.txt"))))
(println (str (io/as-file "")))

(with-open [w (io/writer (io/as-file "writer.txt"))]
  (binding [*out* w] (print "ação λ")))
(println (slurp "writer.txt"))

(let [w (io/writer "borrowed.txt")]
  (println (= w (io/writer w)))
  (with-open [borrowed (io/writer w)]
    (binding [*out* borrowed] (print "borrowed")))
  (println (rejects? (fn [] (binding [*out* w] (flush))))))
(println (slurp "borrowed.txt"))

(let [w (io/writer "unwind.txt")]
  (try
    (with-open [owned (io/writer w)]
      (binding [*out* owned] (print "before-throw"))
      (throw (ex-info "expected" {})))
    (catch Exception _error nil))
  (println (rejects? (fn [] (binding [*out* w] (flush))))))
(println (slurp "unwind.txt"))

(spit "truncate.txt" "old-contents")
(with-open [w (io/writer "truncate.txt")]
  (binding [*out* w] (print "new")))
(println (slurp "truncate.txt"))
(println (rejects? (fn [] (io/as-file 42))))
(println (rejects? (fn [] (io/writer nil))))
(println (rejects? (fn [] (io/writer "missing-parent/out.txt"))))
(println (rejects? (fn [] (io/writer "nul\u0000suffix"))))
