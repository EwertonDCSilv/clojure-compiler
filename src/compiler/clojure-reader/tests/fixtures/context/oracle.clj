(ns reader-context.oracle
  (:import [clojure.lang LispReader$Resolver]
           [java.io PushbackReader StringReader]))

(defn read-forms
  "Reads fixture data without evaluating it. Requires the explicit JVM oracle."
  [path]
  (with-open [reader (PushbackReader. (StringReader. (slurp path)))]
    (let [eof (Object.)]
      (loop [forms []]
        (let [form (read {:eof eof} reader)]
          (if (identical? eof form)
            forms
            (recur (conj forms form))))))))

(let [root "src/compiler/clojure-reader/tests/fixtures/context/"
      resolver (reify LispReader$Resolver
                 (currentNS [_] 'demo.app)
                 (resolveAlias [_ sym] ({'s 'clojure.string} sym))
                 (resolveVar [_ sym] ({'mapped 'clojure.core/map 'String 'demo/String} sym))
                 (resolveClass [_ sym] ({'String 'java.lang.String} sym)))]
  (assert (= "1.12.5" (clojure-version)))
  (binding [*reader-resolver* resolver
            *read-eval* false]
    (doseq [fixture ["namespace" "alias"]]
      (assert (= (mapv #(list 'quote %) (read-forms (str root fixture ".expected.edn")))
                 (mapv #(read-string (str "`" %))
                       (read-forms (str root fixture ".clj"))))))
    (assert (= :demo.app/key (read-string "::key")))
    (assert (= :clojure.string/key (read-string "::s/key")))
    (assert (= :rejected
               (try [:accepted (read-string "::absent/key")]
                    (catch RuntimeException _ :rejected)))))
  (binding [*read-eval* false]
    (assert (= (read-forms (str root "absent.expected.edn"))
               (read-forms (str root "absent.clj")))))
  (println "PASS: 3 context fixtures, current namespace, alias and unknown-alias rejection (Clojure 1.12.5)"))
