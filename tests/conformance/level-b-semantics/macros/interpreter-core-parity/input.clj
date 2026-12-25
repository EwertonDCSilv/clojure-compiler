;; Macro bodies run in the build-time interpreter, which now has the forms and
;; functions the compiled core already had: for and doseq with their
;; modifiers (#1122), letfn (#873), juxt, not-empty, int, read-string, the
;; promoting arithmetic, catch of JDK exception classes and
;; Compiler/CHAR_MAP (#1123).
(ns macros.interpreter-core-parity)

(defmacro pairs [& xs]
  (list 'quote (for [x xs :let [y (* x x)] :when (odd? x) :while (< y 50) z [:a :b]] [x z])))

(defmacro summed [& xs]
  (let [total (atom 0)]
    (doseq [x xs y [1 10]] (swap! total + (* x y)))
    @total))

(defmacro parity [n]
  (letfn [(ev? [k] (if (zero? k) true (od? (dec k))))
          (od? [k] (if (zero? k) false (ev? (dec k))))]
    [(ev? n) (od? n)]))

(defmacro spread [x] ((juxt inc dec str) x))

(defmacro present [& xs] (list 'quote [(not-empty xs) (not-empty []) (not-empty "")]))

(defmacro truncated [x] [(int x) (int \A)])

(defmacro parsed [text] (list 'quote (read-string text)))

(defmacro grown [] [(+' 9223372036854775807 1) (*' 3037000500 3037000500) (-' -9223372036854775808 1)])

(defmacro caught []
  (try (throw (IllegalStateException. "boom"))
       (catch ClassNotFoundException _ :not-found)
       (catch RuntimeException e [:runtime (ex-message e)])))

(defmacro munged [s] (apply str (map #(get clojure.lang.Compiler/CHAR_MAP % (str %)) s)))

(println (pairs 1 2 3 5 7 9))
(println (summed 1 2 3))
(println (parity 7) (parity 10))
(println (spread 5))
(println (present 1 2))
(println (truncated 3.99))
(println (parsed "{:a [1 \"two\" #{3}]}"))
(println (grown))
(println (caught))
(println (munged "a-b?c!"))
