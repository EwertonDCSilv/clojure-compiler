(ns regex.oracle
  (:require [clojure.string :as string])
  (:import [java.io PushbackReader StringReader]
           [java.util.regex Pattern]))

(defn read-forms
  "Reads data without evaluation or automatic location metadata."
  [source]
  (with-open [reader (PushbackReader. (StringReader. source))]
    (let [eof (Object.)]
      (loop [forms []]
        (let [form (read {:eof eof} reader)]
          (if (identical? eof form) forms (recur (conj forms form))))))))

(let [root "src/compiler/clojure-reader/tests/fixtures/regex/"
      forms (read-forms (slurp (str root "valid.clj")))
      output (mapv pr-str forms)]
  (assert (= "1.12.5" (clojure-version)))
  (assert (= 17 (count forms)))
  (assert (every? #(instance? Pattern %) forms))
  (doseq [[pattern printed] (map vector forms output)]
    (assert (= (.pattern ^Pattern pattern) (.pattern ^Pattern (read-string printed)))))
  (if (= ["--export"] *command-line-args*)
    (doseq [line output] (println line))
    (assert (= output (string/split-lines (slurp (str root "valid.expected.txt"))))))
  (doseq [source ["#\"" "#\"ação" "#\"abc\\" "#\"escaped\\\""]]
    (assert (= :rejected (try [:accepted (read-string source)]
                            (catch RuntimeException _ :rejected))) source))
  ;; The native reader deliberately retains these uncompiled patterns as data.
  (doseq [source ["#\"[\"" "#\"(\"" "#\"\\q\""]]
    (assert (= :rejected (try [:accepted (read-string source)]
                            (catch RuntimeException _ :rejected))) source))
  (doseq [source ["#\"line\nfeed\"" "#\"line\\\nfeed\""]]
    (assert (= (subs source 2 (dec (count source))) (.pattern ^Pattern (read-string source)))))
  (let [pattern (read-string "#\"\\d+\"")]
    (assert (= [true false "\\d+" "#\"\\d+\"" "#\"\\d+\""]
               [(= pattern pattern) (= pattern (read-string "#\"\\d+\""))
                (str pattern) (pr-str pattern) (print-str pattern)])))
  (assert (= "(quote #\"\\d+\")" (pr-str (read-string "`#\"\\d+\""))))
  (when-not (= ["--export"] *command-line-args*)
    (println "PASS: 17 regex literals, 4 malformed literals, 3 deferred-validation differences, newline and bootstrap identity/printing checks (Clojure 1.12.5)")))
