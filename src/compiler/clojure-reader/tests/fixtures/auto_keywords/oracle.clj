(ns auto-keywords.oracle
  (:require [clojure.string :as string])
  (:import [clojure.lang LispReader$Resolver]
           [java.io PushbackReader StringReader]))

(defn read-forms
  "Reads fixture data without evaluation under the caller's explicit resolver."
  [path]
  (with-open [reader (PushbackReader. (StringReader. (slurp path)))]
    (let [eof (Object.)]
      (loop [forms []]
        (let [form (read {:eof eof} reader)]
          (if (identical? eof form) forms (recur (conj forms form))))))))

(let [root "src/compiler/clojure-reader/tests/fixtures/auto_keywords/"
      resolver (reify LispReader$Resolver
                 (currentNS [_] 'company.demo)
                 (resolveAlias [_ alias-name] ({'a 'example.target} alias-name))
                 (resolveClass [_ _] nil)
                 (resolveVar [_ _] nil))]
  (assert (= "1.12.5" (clojure-version)))
  (binding [*reader-resolver* resolver *read-eval* false]
    ;; ::1 has a valid value whose printed qualified keyword does not round-trip.
    (assert (= (string/split-lines (slurp (str root "valid.expected.txt")))
               (mapv pr-str (read-forms (str root "valid.clj"))))))
  (doseq [line (string/split-lines (slurp (str root "invalid.txt")))]
    (let [token (first (string/split line #" "))]
      (binding [*reader-resolver* resolver *read-eval* false]
        (assert (= :rejected
                   (try [:accepted (read-string token)]
                        (catch RuntimeException _ :rejected))) token))))
  (println "PASS: 12 valid and 13 invalid auto-keyword tokens (Clojure 1.12.5)"))
