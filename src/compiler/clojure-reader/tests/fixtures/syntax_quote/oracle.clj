(ns syntax-quote.oracle
  (:require [clojure.string :as string]
            [clojure.walk :as walk])
  (:import [clojure.lang LispReader$Resolver]
           [java.io PushbackReader StringReader]))

(defn canonical-gensyms
  "Renames generated identities bijectively, preserving sharing across templates."
  [forms]
  (let [identities (atom {})]
    (walk/postwalk
     (fn [node]
       (if-let [[_ stem] (and (symbol? node)
                             (re-matches #"(.+)__\d+(?:_\d+)?__auto__" (name node)))]
         (let [generated-symbol (or (@identities (name node))
             (let [generated-symbol (symbol (str stem "__g" (count @identities) "__auto__"))]
               (swap! identities assoc (name node) generated-symbol)
               generated-symbol))]
           (if-let [prefix (namespace node)] (symbol prefix (name generated-symbol)) generated-symbol))
         node))
     forms)))

(let [root "src/compiler/clojure-reader/tests/fixtures/syntax_quote/"
      resolver (reify LispReader$Resolver
                 (currentNS [_] 'demo)
                 (resolveAlias [_ alias-name] ({'a 'aliased.lib} alias-name))
                 (resolveClass [_ class-name] ({'String 'java.lang.String} class-name))
                 (resolveVar [_ var-name] ({'map 'clojure.core/map} var-name)))]
  (assert (= "1.12.5" (clojure-version)))
  (binding [*reader-resolver* resolver *read-eval* false]
    (let [forms (with-open [reader (PushbackReader. (StringReader. (slurp (str root "valid.clj"))))]
                  (let [eof (Object.)]
                    (loop [forms []]
                      (let [form (read {:eof eof} reader)]
                        (if (identical? eof form) forms (recur (conj forms form)))))))
          output (mapv pr-str (canonical-gensyms forms))]
      (if (= ["--export"] *command-line-args*)
        (doseq [line output] (println line))
        (assert (= output (string/split-lines (slurp (str root "valid.expected.txt")))))))
    (doseq [line (string/split-lines (slurp (str root "invalid.txt")))]
      (let [source (subs line 0 (string/last-index-of line " E"))]
        (assert (= :rejected (try [:accepted (read-string source)]
                                (catch RuntimeException _ :rejected))) source))))
  (when-not (= ["--export"] *command-line-args*)
    (println "PASS: 48 syntax-quote forms and 12 invalid templates (Clojure 1.12.5)")))
